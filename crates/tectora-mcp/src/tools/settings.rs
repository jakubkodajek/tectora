//! The settings tools: the guide, reading and changing the user's settings.

use serde_json::{Value, json};
use tectora_core::settings::{
    FOLDER_KEYS, FolderRequest, RoofDefaults, Settings, SettingsError, env_projects_dir,
};

use crate::Server;
use crate::args::{arg_str, whole_arg};
use crate::server::ToolResult;
use crate::tools::{schema, summary_prop};

/// The settings whose null means "back to the default".
const NULL_RESETS: [&str; 3] = ["projects_dir", "drawings_dir", "locale"];

pub(crate) fn tectora_guide_tool() -> Value {
    let mut topics: Vec<&str> = crate::guide::topics();
    topics.push("all");
    json!({
        "name": "tectora_guide",
        "description": "Read first, with no argument: the rules for every role and an index of the guide (Tectora's roof model, units, result codes, how to turn a technical drawing into a roof, the independent check). Then `role: builder` and `step` 1 to 6 before each step of building a roof, or `topic` for one part (`all` for the whole guide). Asked to check a job: call start_check, whose answer is the checker's brief (`role: checker` gives the same).",
        "inputSchema": schema(json!({
            "role": { "type": "string", "enum": ["builder", "checker"], "description": "builder: builds a roof from drawings and has it checked by a checker subagent it starts; checker: checks a job with a fresh context, as the builder's subagent or in another chat the user opens." },
            "step": { "type": "integer", "description": "The builder's step, 1 to 6." },
            "topic": { "type": "string", "enum": topics, "description": "One part of the guide; `all` for the whole guide. Wins over `role`." },
        }), &[]),
    })
}

pub(crate) fn get_settings_tool() -> Value {
    json!({
        "name": "get_settings",
        "description": "The user's Tectora settings: projects folder, drawings inbox folder (technical drawings to build roofs from), language, theme, default pitch / eave height / overhang for new roofs, AI follow mode.",
        "inputSchema": schema(json!({}), &[]),
    })
}

pub(crate) fn update_settings_tool() -> Value {
    json!({
        "name": "update_settings",
        "description": "Change Tectora settings, same as the app's Settings screen. Pass only the keys to change; null resets a folder or the language to its default. A new projects_dir or drawings_dir is only a request: the app asks the user to allow it, and the folders stay as they are until then. Every other change applies at once and is shown to the user with your summary and the values before and after, to accept or revert (`settings.ai_changes`). Only one folder request waits at a time: a new one replaces it, so send both folders in one call. The `note` says what was applied, what waits, what an earlier request lost and what cannot take effect.",
        "inputSchema": schema(json!({
            "projects_dir": { "type": ["string", "null"], "description": "Absolute path of the design library folder." },
            "drawings_dir": { "type": ["string", "null"], "description": "Absolute path of the drawings inbox; default <projects_dir>/drawings. Not a whole drive." },
            "locale": { "type": ["string", "null"], "enum": ["cs", "sk", "en", "de", null] },
            "theme": { "type": "string", "enum": ["system", "light", "dark"] },
            "roof_defaults": {
                "type": "object",
                "properties": {
                    "pitch_deg": { "type": "number", "minimum": RoofDefaults::PITCH.0, "maximum": RoofDefaults::PITCH.1 },
                    "eave_height": { "type": "number", "minimum": RoofDefaults::EAVE.0, "maximum": RoofDefaults::EAVE.1 },
                    "overhang": { "type": "number", "minimum": RoofDefaults::OVERHANG.0, "maximum": RoofDefaults::OVERHANG.1 }
                }
            },
            "follow_ai": { "type": "boolean" },
            "summary": summary_prop()
        }), &["summary"]),
    })
}

impl Server {
    /// `tectora_guide`: the index, a role's part, a step or a topic.
    pub(crate) fn tectora_guide(&self, args: &Value) -> ToolResult {
        let role = args.get("role").and_then(Value::as_str);
        let topic = args.get("topic").and_then(Value::as_str);
        // A whole number, also as `1.0` (BUG-009).
        let step: Option<u64> = whole_arg(args, "step", 0, 1_000_000)
            .map_err(|_| "guide_argument: `step` must be 1 to 6")?;
        crate::guide::answer(role, step, topic).map(Value::String)
    }

    /// Writes the settings file. A server that uses the jobs folder of the
    /// settings switches to a new one at its next call, once the user has
    /// allowed it (`Server::follow_jobs_folder`).
    pub(crate) fn update_settings(&mut self, args: &Value) -> ToolResult {
        let summary = arg_str(args, "summary")?.to_string();
        // Everything but the summary is a setting.
        let mut patch = args.clone();
        if let Some(o) = patch.as_object_mut() {
            o.remove("summary");
            // Null resets a folder or the language; any other setting it
            // leaves out (PAR-007).
            if let Some(d) = o.get_mut("roof_defaults").and_then(Value::as_object_mut) {
                d.retain(|_, v| !v.is_null());
            }
            // Roof defaults without a value name no setting either.
            o.retain(|k, v| {
                (!v.is_null() && !(k == "roof_defaults" && *v == json!({})))
                    || NULL_RESETS.contains(&k.as_str())
            });
        }
        // A settings file that cannot be read is refused as the library
        // tools refuse it, never replaced by the defaults and the patch
        // (audit r3 ERR-301); `Settings::update` refuses it too, under the lock.
        let (read, problem) = Settings::load_checked();
        if let Some(e) = problem {
            return Err(self.settings_unreadable(&e));
        }
        let refused = |e: SettingsError| format!("settings not saved: {}", e.explain());
        // The folders it asks for are judged before the lock is taken
        // (`DATA-011`), and again on the settings as they are then.
        read.patched_by_ai(&patch, &self.client, &summary)
            .map_err(refused)?;
        // Read, changed and written under the settings lock: a change the
        // user makes in the app at the same moment is not lost, nor this one (TEST-307).
        let mut asked = false;
        let (old, next) = Settings::update(|s| {
            let (next, a) = s.patched_by_ai(&patch, &self.client, &summary)?;
            asked = a;
            Ok(next)
        })
        .map_err(|e| match e {
            SettingsError::Unreadable(e) => self.settings_unreadable(&e),
            e => refused(e),
        })?;
        let mut out = next.describe();
        let mut notes: Vec<String> = Vec::new();
        let folders = self.folder_notes(&old, &next, &patch, asked);
        if next == old && !asked {
            // Nothing for the app's status line either (ERR-25).
            notes.push(if patch.as_object().is_none_or(|o| o.is_empty()) {
                "Nothing changed: the call names no setting to change.".into()
            } else if folders.is_empty() {
                "Nothing changed: the settings already have these values.".into()
            } else {
                "Nothing changed.".into()
            });
        } else {
            self.live(
                "settings",
                None,
                format!("Changed Tectora settings: {summary}"),
                None,
            );
        }
        if next.ai_changes.last().map(|c| c.id) != old.ai_changes.last().map(|c| c.id) {
            // Applied at once, but the user sees it and can put the old
            // values back (UX-003).
            notes.push(
                "Applied. The app shows the user this change with your summary and the values before and after, to Accept or Revert; call get_settings later to see the answer (`ai_changes`)."
                    .into(),
            );
        }
        if asked {
            // The folders change only when the user allows it in the app
            // (ARCH-052); this server keeps its library until then.
            notes.push(
                "The folder change waits for the user: the app asks them to allow it. Until then the jobs folder and the drawings inbox stay as they are; call get_settings later to see the answer."
                    .into(),
            );
        }
        notes.extend(folders);
        if !notes.is_empty() {
            out["note"] = json!(notes.join(" "));
        }
        Ok(out)
    }

    /// What the answer says of the folders a call names (SES-13): a folder
    /// that cannot or need not change, the earlier request this one
    /// replaced, and one that still waits. `old` and `next` are the settings
    /// before and after; `asked`: the call made a request.
    fn folder_notes(
        &self,
        old: &Settings,
        next: &Settings,
        patch: &Value,
        asked: bool,
    ) -> Vec<String> {
        let named: Vec<&str> = (FOLDER_KEYS.into_iter())
            .filter(|k| patch.get(k).is_some())
            .collect();
        let mut notes = Vec::new();
        if named.is_empty() {
            return notes;
        }
        let listed = |changes: &mut dyn Iterator<Item = (&String, &Value)>| {
            let all: Vec<String> = changes
                .map(|(k, v)| format!("`{k}` {}", v.as_str().unwrap_or("back to its default")))
                .collect();
            all.join(", ")
        };
        for key in named {
            let alone = json!({ key: patch[key].clone() });
            if !matches!(old.patched_by_ai(&alone, &self.client, ""), Ok((_, false))) {
                continue;
            }
            notes.push(if key == "projects_dir" && env_projects_dir().is_some() {
                format!(
                    "`projects_dir` cannot be changed here: the jobs folder is set by the environment variable TECTORA_PROJECTS_DIR ({}), which wins over the setting, so the user was not asked. Tell the user to change that variable.",
                    next.projects_dir().display()
                )
            } else {
                let now = match key {
                    "projects_dir" => next.projects_dir(),
                    _ => next.drawings_dir(),
                };
                format!("`{key}` already is {}, so the user was not asked.", now.display())
            });
        }
        let Some(before): Option<&FolderRequest> = old.folder_request.as_ref() else {
            return notes;
        };
        if !asked {
            notes.push(format!(
                "The earlier folder request ({}, by {}) still waits for the user, who allows or declines it in the app; this call did not withdraw it.",
                listed(&mut before.changes.iter()),
                before.by
            ));
            return notes;
        }
        let kept = next.folder_request.as_ref().map(|r| &r.changes);
        let lost = listed(
            &mut (before.changes.iter()).filter(|(k, v)| kept.and_then(|c| c.get(*k)) != Some(*v)),
        );
        if !lost.is_empty() {
            notes.push(format!(
                "This request replaced the earlier one by {}, which the user had not answered: {lost} is no longer asked for. To ask for both folders, send both in one call.",
                before.by
            ));
        }
        notes
    }
}
