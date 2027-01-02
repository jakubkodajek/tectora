//! The MCP server's tests, one file per subject, and what they share.

mod bounds;
mod buildable;
mod busy;
mod check;
mod check_mode;
mod check_panel;
mod core_tools;
mod direction_change;
mod dormer_fronts;
mod drawings;
mod edit_fuzz;
mod editor_tools;
mod export_bound;
mod export_lock;
mod guide;
mod hunt_whole_p1;
mod hunt_whole_p10;
mod hunt_whole_p1_readers;
mod hunt_whole_p2;
mod hunt_whole_p3;
mod hunt_whole_p4;
mod hunt_whole_p5;
mod hunt_whole_p8;
mod hunt_whole_p9;
mod hunt_whole_r2_check;
mod hunt_whole_r2_core;
mod hunt_whole_r2_draw;
mod hunt_whole_r2_final;
mod hunt_whole_r2_obj;
mod hunt_whole_r2_text;
mod hunt_whole_r2_walls;
mod hunt_whole_r3_check;
mod hunt_whole_r3_draw;
mod hunt_whole_r3_tools;
mod input;
mod job_answers;
mod job_files;
mod material_names;
mod object_edits;
mod object_pairs;
mod object_shapes;
mod object_values;
mod outline_matching;
mod outline_moved;
mod own_consumers;
mod parity;
mod parity_values;
mod point_walls;
mod present;
mod real_model;
mod relay;
mod review_moved;
mod roof_continues;
mod same_place;
mod save_steps;
mod session;
mod special_roofs;
mod tool_coverage;
mod towers_and_arcs;
mod trash;
mod unread_log;
mod write_answers;

/// Tests that read or write the settings file (through
/// `TECTORA_CONFIG_DIR`) run one at a time, so one never sees the
/// other's half-written defaults.
pub(super) static SETTINGS_FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());
