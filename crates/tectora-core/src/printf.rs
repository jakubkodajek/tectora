//! Numbers as `printf("%f")` and `sscanf("%f")` of the C runtime print and
//! read them, in single precision: the price-sheet list takes its lengths
//! and areas so (`export::list::sol_value`), and the port its files.

/// What the wall stage reads back from a value the core printed with
/// `%10.5f`.
pub fn requantize(v: f32) -> f32 {
    let mut s = String::new();
    put_f(&mut s, v as f64, 0, 5);
    scan_f32(&s).unwrap_or(0.0)
}

/// `sscanf("%f")`: the decimal is converted to a double and stored as a
/// float. The CRT drops the sign of a zero, so "-0.00000" reads as +0.0.
pub fn scan_f32(tok: &str) -> Option<f32> {
    let v = tok.parse::<f64>().ok()? as f32;
    Some(if v == 0.0 { 0.0 } else { v })
}

/// Appends `v` as `printf("%<width>.<prec>f")` of DACAD's CRT does it.
///
/// That CRT first converts the value to 17 significant digits and then
/// rounds that digit string half up at the requested place, so an exact
/// tie such as 20.015625 prints as 20.01563 (glibc and Rust round it to
/// even: 20.01562). The sign of a negative zero is printed.
pub fn put_f(out: &mut String, v: f64, width: usize, prec: usize) {
    let neg = v.is_sign_negative();
    let a = v.abs();
    let s = format!("{a:.16e}");
    let (mant, exp) = s.split_once('e').unwrap_or((&s, "0"));
    let mut digits: Vec<u8> = mant.bytes().filter(u8::is_ascii_digit).collect();
    let mut decpt: i64 = exp.parse::<i64>().unwrap_or(0) + 1;
    if a == 0.0 {
        digits = vec![b'0'];
        decpt = 1;
    }
    let keep = decpt + prec as i64;
    let mut kept: Vec<u8> = if keep < 0 {
        Vec::new()
    } else {
        let k = keep as usize;
        let round_up = digits.get(k).is_some_and(|&d| d >= b'5');
        let mut d: Vec<u8> = digits.iter().copied().take(k).collect();
        while d.len() < k {
            d.push(b'0');
        }
        if round_up {
            let mut i = d.len();
            loop {
                if i == 0 {
                    d.insert(0, b'1');
                    decpt += 1;
                    break;
                }
                i -= 1;
                if d[i] == b'9' {
                    d[i] = b'0';
                } else {
                    d[i] += 1;
                    break;
                }
            }
        }
        d
    };
    if keep < 0 {
        decpt = 0;
    }
    // Integer part and fraction from the digit string.
    let mut body = String::new();
    if decpt <= 0 {
        body.push('0');
        if prec > 0 {
            body.push('.');
            let zeros = (-decpt) as usize;
            for _ in 0..zeros.min(prec) {
                body.push('0');
            }
            for &d in kept.iter().take(prec.saturating_sub(zeros)) {
                body.push(d as char);
            }
            while body.len() < prec + 2 {
                body.push('0');
            }
        }
    } else {
        let ip = decpt as usize;
        while kept.len() < ip + prec {
            kept.push(b'0');
        }
        for &d in &kept[..ip] {
            body.push(d as char);
        }
        if prec > 0 {
            body.push('.');
            for &d in &kept[ip..ip + prec] {
                body.push(d as char);
            }
        }
    }
    let len = body.len() + usize::from(neg);
    for _ in len..width {
        out.push(' ');
    }
    if neg {
        out.push('-');
    }
    out.push_str(&body);
}
