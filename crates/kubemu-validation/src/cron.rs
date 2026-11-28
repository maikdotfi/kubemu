//! Cron schedules as CronJobs use them: `cron.ParseStandard` of
//! `github.com/robfig/cron/v3` (five fields; `@yearly`, `@annually`,
//! `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`, `@every
//! <duration>`; an optional `TZ=`/`CRON_TZ=` prefix), through upstream's
//! `parsers.ParseCronScheduleWithPanicRecovery`, error messages included,
//! and the schedules' `Next`.
//!
//! Time zones: kubemu has no zone database. `UTC` (and the empty name) is
//! UTC; `Local` is accepted and treated as UTC; every other name is
//! reported as unknown, as Go reports a zone it cannot load.

/// Where a schedule's times are computed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Utc,
    /// The process's zone upstream; UTC in kubemu.
    Local,
}

/// A parsed schedule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schedule {
    /// `SpecSchedule`: bit sets of the matching values (the top bit set
    /// when the field was `*` or `?`). Seconds are always 0.
    Spec {
        minute: u64,
        hour: u64,
        dom: u64,
        month: u64,
        dow: u64,
        location: Location,
    },
    /// `ConstantDelaySchedule` (`@every`): whole seconds, at least 1.
    Every(u64),
}

const STAR: u64 = 1 << 63;

struct Bounds {
    min: u64,
    max: u64,
    names: &'static [(&'static str, u64)],
}

const MINUTES: Bounds = Bounds {
    min: 0,
    max: 59,
    names: &[],
};
const HOURS: Bounds = Bounds {
    min: 0,
    max: 23,
    names: &[],
};
const DOM: Bounds = Bounds {
    min: 1,
    max: 31,
    names: &[],
};
const MONTHS: Bounds = Bounds {
    min: 1,
    max: 12,
    names: &[
        ("jan", 1),
        ("feb", 2),
        ("mar", 3),
        ("apr", 4),
        ("may", 5),
        ("jun", 6),
        ("jul", 7),
        ("aug", 8),
        ("sep", 9),
        ("oct", 10),
        ("nov", 11),
        ("dec", 12),
    ],
};
const DOW: Bounds = Bounds {
    min: 0,
    max: 6,
    names: &[
        ("sun", 0),
        ("mon", 1),
        ("tue", 2),
        ("wed", 3),
        ("thu", 4),
        ("fri", 5),
        ("sat", 6),
    ],
};

/// `time.LoadLocation`, for the names kubemu knows (see the module docs).
pub fn load_location(name: &str) -> Result<Location, String> {
    match name {
        "" | "UTC" => Ok(Location::Utc),
        "Local" => Ok(Location::Local),
        _ if name.contains("..") || name.starts_with(['/', '\\']) => {
            Err("time: invalid location name".into())
        }
        _ => Err(format!("unknown time zone {name}")),
    }
}

/// `parsers.ParseCronScheduleWithPanicRecovery(spec)`: the schedule, or
/// upstream's error message.
pub fn parse_standard(spec: &str) -> Result<Schedule, String> {
    if spec.is_empty() {
        return Err("empty spec string".into());
    }
    let mut location = Location::Local;
    let mut spec = spec;
    if spec.starts_with("TZ=") || spec.starts_with("CRON_TZ=") {
        // Upstream slices up to the first space, and panics without one.
        let Some(i) = spec.find(' ') else {
            return Err(
                "invalid schedule format: runtime error: slice bounds out of range [:-1]".into(),
            );
        };
        let eq = spec.find('=').unwrap_or(0);
        let name = &spec[eq + 1..i];
        location = load_location(name).map_err(|e| format!("provided bad location {name}: {e}"))?;
        spec = spec[i..].trim();
    }
    if spec.starts_with('@') {
        return descriptor(spec, location);
    }
    let fields: Vec<&str> = spec.split_whitespace().collect();
    if fields.len() != 5 {
        return Err(format!(
            "expected exactly 5 fields, found {}: [{}]",
            fields.len(),
            fields.join(" ")
        ));
    }
    Ok(Schedule::Spec {
        minute: field(fields[0], &MINUTES)?,
        hour: field(fields[1], &HOURS)?,
        dom: field(fields[2], &DOM)?,
        month: field(fields[3], &MONTHS)?,
        dow: field(fields[4], &DOW)?,
        location,
    })
}

fn descriptor(spec: &str, location: Location) -> Result<Schedule, String> {
    let only = |b: &Bounds| 1u64 << b.min;
    let all = |b: &Bounds| bits(b.min, b.max, 1) | STAR;
    let (minute, hour) = (only(&MINUTES), only(&HOURS));
    let (dom, month, dow) = match spec {
        "@yearly" | "@annually" => (only(&DOM), only(&MONTHS), all(&DOW)),
        "@monthly" => (only(&DOM), all(&MONTHS), all(&DOW)),
        "@weekly" => (all(&DOM), all(&MONTHS), only(&DOW)),
        "@daily" | "@midnight" => (all(&DOM), all(&MONTHS), all(&DOW)),
        "@hourly" => {
            return Ok(Schedule::Spec {
                minute,
                hour: all(&HOURS),
                dom: all(&DOM),
                month: all(&MONTHS),
                dow: all(&DOW),
                location,
            });
        }
        _ => {
            if let Some(d) = spec.strip_prefix("@every ") {
                let ns = parse_duration(d)
                    .map_err(|e| format!("failed to parse duration {spec}: {e}"))?;
                return Ok(Schedule::Every(
                    (ns.max(1_000_000_000) / 1_000_000_000) as u64,
                ));
            }
            return Err(format!("unrecognized descriptor: {spec}"));
        }
    };
    Ok(Schedule::Spec {
        minute,
        hour,
        dom,
        month,
        dow,
        location,
    })
}

/// `getField`: comma-separated ranges (empty ones skipped).
fn field(f: &str, b: &Bounds) -> Result<u64, String> {
    f.split(',')
        .filter(|r| !r.is_empty())
        .try_fold(0, |acc, r| Ok(acc | range(r, b)?))
}

/// `getRange`: `*`, `?`, `n`, `n-m`, each with an optional `/step`.
fn range(expr: &str, b: &Bounds) -> Result<u64, String> {
    let range_and_step: Vec<&str> = expr.split('/').collect();
    let low_high: Vec<&str> = range_and_step[0].split('-').collect();
    let (start, mut end, mut extra);
    if low_high[0] == "*" || low_high[0] == "?" {
        (start, end, extra) = (b.min, b.max, STAR);
    } else {
        start = int_or_name(low_high[0], b)?;
        end = match low_high.len() {
            1 => start,
            2 => int_or_name(low_high[1], b)?,
            _ => return Err(format!("too many hyphens: {expr}")),
        };
        extra = 0;
    }
    let step = match range_and_step.len() {
        1 => 1,
        2 => {
            let step = parse_uint(range_and_step[1])?;
            if low_high.len() == 1 {
                end = b.max;
            }
            if step > 1 {
                extra = 0;
            }
            step
        }
        _ => return Err(format!("too many slashes: {expr}")),
    };
    if start < b.min {
        return Err(format!(
            "beginning of range ({start}) below minimum ({}): {expr}",
            b.min
        ));
    }
    if end > b.max {
        return Err(format!(
            "end of range ({end}) above maximum ({}): {expr}",
            b.max
        ));
    }
    if start > end {
        return Err(format!(
            "beginning of range ({start}) beyond end of range ({end}): {expr}"
        ));
    }
    if step == 0 {
        return Err(format!("step of range should be a positive number: {expr}"));
    }
    Ok(bits(start, end, step) | extra)
}

fn bits(min: u64, max: u64, step: u64) -> u64 {
    (min..=max)
        .step_by(usize::try_from(step).unwrap_or(usize::MAX))
        .fold(0, |acc, i| acc | 1 << i)
}

fn int_or_name(expr: &str, b: &Bounds) -> Result<u64, String> {
    let lower = expr.to_lowercase();
    match b.names.iter().find(|(n, _)| *n == lower) {
        Some((_, v)) => Ok(*v),
        None => parse_uint(expr),
    }
}

/// `mustParseInt`: `strconv.Atoi`, then not negative.
fn parse_uint(expr: &str) -> Result<u64, String> {
    let n = atoi(expr).map_err(|e| format!("failed to parse int from {expr}: {e}"))?;
    if n < 0 {
        return Err(format!("negative number ({n}) not allowed: {expr}"));
    }
    Ok(n.unsigned_abs())
}

/// `strconv.Atoi` on a 64-bit platform, with its error messages.
fn atoi(s: &str) -> Result<i64, String> {
    let err = |what: &str| format!("strconv.Atoi: parsing {}: {what}", strconv_quote(s));
    let (neg, digits) = match s.as_bytes().first() {
        Some(b'+') => (false, &s[1..]),
        Some(b'-') => (true, &s[1..]),
        _ => (false, s),
    };
    if digits.is_empty() {
        return Err(err("invalid syntax"));
    }
    let mut n: u64 = 0;
    for c in digits.bytes() {
        if !c.is_ascii_digit() {
            return Err(err("invalid syntax"));
        }
        n = n
            .checked_mul(10)
            .and_then(|n| n.checked_add(u64::from(c - b'0')))
            .ok_or_else(|| err("value out of range"))?;
    }
    if neg {
        0i64.checked_sub_unsigned(n)
            .ok_or_else(|| err("value out of range"))
    } else {
        i64::try_from(n).map_err(|_| err("value out of range"))
    }
}

/// `strconv.Quote`, close enough for what a schedule field holds.
fn strconv_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x07' => out.push_str("\\a"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x0b' => out.push_str("\\v"),
            ' ' => out.push(' '),
            c if c < ' ' || c == '\x7f' => out.push_str(&format!("\\x{:02x}", u32::from(c))),
            c if c.is_control() || c.is_whitespace() || c == '\u{ad}' => {
                if u32::from(c) < 0x10000 {
                    out.push_str(&format!("\\u{:04x}", u32::from(c)));
                } else {
                    out.push_str(&format!("\\U{:08x}", u32::from(c)));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The `quote` of Go's `time` package: non-ASCII and control bytes as
/// `\x..`.
fn time_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        if !c.is_ascii() || c < ' ' {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("\\x{b:02x}"));
            }
        } else {
            if c == '"' || c == '\\' {
                out.push('\\');
            }
            out.push(c);
        }
    }
    out.push('"');
    out
}

/// `time.ParseDuration`: nanoseconds, or Go's error message.
pub fn parse_duration(s: &str) -> Result<i64, String> {
    const MAX: u64 = 1 << 63;
    let orig = s;
    let invalid = || format!("time: invalid duration {}", time_quote(orig));
    let mut s = s;
    let mut neg = false;
    if let Some(c) = s.chars().next()
        && (c == '-' || c == '+')
    {
        neg = c == '-';
        s = &s[1..];
    }
    if s == "0" {
        return Ok(0);
    }
    if s.is_empty() {
        return Err(invalid());
    }
    let mut d: u64 = 0;
    while !s.is_empty() {
        let b = s.as_bytes();
        if !(b[0] == b'.' || b[0].is_ascii_digit()) {
            return Err(invalid());
        }
        // Consume [0-9]*.
        let n = b.iter().take_while(|c| c.is_ascii_digit()).count();
        let mut v: u64 = 0;
        for &c in &b[..n] {
            if v > MAX / 10 {
                return Err(invalid());
            }
            v = v * 10 + u64::from(c - b'0');
            if v > MAX {
                return Err(invalid());
            }
        }
        let pre = n > 0;
        s = &s[n..];
        // Consume (\.[0-9]*)?.
        let (mut f, mut scale, mut post) = (0u64, 1f64, false);
        if s.starts_with('.') {
            s = &s[1..];
            let n = s.bytes().take_while(u8::is_ascii_digit).count();
            let mut overflow = false;
            for c in s[..n].bytes() {
                if overflow {
                    continue;
                }
                if f > (MAX - 1) / 10 {
                    overflow = true;
                    continue;
                }
                let y = f * 10 + u64::from(c - b'0');
                if y > MAX {
                    overflow = true;
                    continue;
                }
                f = y;
                scale *= 10.0;
            }
            post = n > 0;
            s = &s[n..];
        }
        if !pre && !post {
            return Err(invalid());
        }
        // Consume the unit.
        let i = s
            .bytes()
            .position(|c| c == b'.' || c.is_ascii_digit())
            .unwrap_or(s.len());
        if i == 0 {
            return Err(format!(
                "time: missing unit in duration {}",
                time_quote(orig)
            ));
        }
        let u = &s[..i];
        s = &s[i..];
        let unit: u64 = match u {
            "ns" => 1,
            "us" | "\u{b5}s" | "\u{3bc}s" => 1_000,
            "ms" => 1_000_000,
            "s" => 1_000_000_000,
            "m" => 60_000_000_000,
            "h" => 3_600_000_000_000,
            _ => {
                return Err(format!(
                    "time: unknown unit {} in duration {}",
                    time_quote(u),
                    time_quote(orig)
                ));
            }
        };
        if v > MAX / unit {
            return Err(invalid());
        }
        v *= unit;
        if f > 0 {
            v += (f as f64 * (unit as f64 / scale)) as u64;
            if v > MAX {
                return Err(invalid());
            }
        }
        d += v;
        if d > MAX {
            return Err(invalid());
        }
    }
    if neg {
        return Ok(0i64.wrapping_sub_unsigned(d));
    }
    i64::try_from(d).map_err(|_| invalid())
}

/// A UTC civil time.
#[derive(Clone, Copy, Debug)]
struct Civil {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    // Howard Hinnant's algorithm; a day past the month's end carries over.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

impl Civil {
    fn of(t: i64) -> Self {
        let (days, secs) = (t.div_euclid(86_400), t.rem_euclid(86_400));
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        Self {
            year,
            month,
            day,
            hour: secs / 3600,
            minute: secs % 3600 / 60,
            second: secs % 60,
        }
    }

    /// `time.Date`, normalizing a month past December.
    fn at(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> i64 {
        let (year, month) = (
            year + (month - 1).div_euclid(12),
            (month - 1).rem_euclid(12) + 1,
        );
        days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second
    }

    fn weekday(t: i64) -> i64 {
        (t.div_euclid(86_400) + 4).rem_euclid(7)
    }
}

fn has(bits: u64, v: i64) -> bool {
    bits & (1u64 << v) != 0
}

impl Schedule {
    /// `Schedule.Next`: the first activation strictly after `t` (Unix
    /// seconds, sub-second parts already dropped), or `None` when there is
    /// none within five years (upstream's zero time).
    pub fn next(&self, t: i64) -> Option<i64> {
        let (minute, hour, dom, month, dow) = match *self {
            Schedule::Every(d) => return Some(t + i64::try_from(d).unwrap_or(i64::MAX)),
            Schedule::Spec {
                minute,
                hour,
                dom,
                month,
                dow,
                ..
            } => (minute, hour, dom, month, dow),
        };
        let day_matches = |t: i64| {
            let c = Civil::of(t);
            let (d, w) = (has(dom, c.day), has(dow, Civil::weekday(t)));
            if dom & STAR != 0 || dow & STAR != 0 {
                d && w
            } else {
                d || w
            }
        };
        let mut t = t + 1;
        let year_limit = Civil::of(t).year + 5;
        let mut added = false;
        'wrap: loop {
            if Civil::of(t).year > year_limit {
                return None;
            }
            while !has(month, Civil::of(t).month) {
                let c = Civil::of(t);
                if !added {
                    added = true;
                    t = Civil::at(c.year, c.month, 1, 0, 0, 0);
                }
                let c = Civil::of(t);
                t = Civil::at(c.year, c.month + 1, c.day, c.hour, c.minute, c.second);
                if Civil::of(t).month == 1 {
                    continue 'wrap;
                }
            }
            while !day_matches(t) {
                if !added {
                    added = true;
                    let c = Civil::of(t);
                    t = Civil::at(c.year, c.month, c.day, 0, 0, 0);
                }
                t += 86_400;
                if Civil::of(t).day == 1 {
                    continue 'wrap;
                }
            }
            while !has(hour, Civil::of(t).hour) {
                if !added {
                    added = true;
                    t -= t.rem_euclid(3600);
                }
                t += 3600;
                if Civil::of(t).hour == 0 {
                    continue 'wrap;
                }
            }
            while !has(minute, Civil::of(t).minute) {
                if !added {
                    added = true;
                    t -= t.rem_euclid(60);
                }
                t += 60;
                if Civil::of(t).minute == 0 {
                    continue 'wrap;
                }
            }
            while Civil::of(t).second != 0 {
                added = true;
                t += 1;
                if Civil::of(t).second == 0 {
                    continue 'wrap;
                }
            }
            return Some(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unix seconds of a UTC civil time.
    fn at(y: i64, mo: i64, d: i64, h: i64, mi: i64) -> i64 {
        Civil::at(y, mo, d, h, mi, 0)
    }

    fn next(spec: &str, t: i64) -> i64 {
        parse_standard(spec).unwrap().next(t).unwrap()
    }

    fn err(spec: &str) -> String {
        parse_standard(spec).unwrap_err()
    }

    #[test]
    fn civil_round_trips() {
        assert_eq!(at(1970, 1, 1, 0, 0), 0);
        assert_eq!(at(2026, 11, 28, 0, 0), 1_795_824_000);
        // Thursday.
        assert_eq!(Civil::weekday(0), 4);
        let c = Civil::of(at(2024, 2, 29, 13, 7) + 9);
        assert_eq!(
            (c.year, c.month, c.day, c.hour, c.minute, c.second),
            (2024, 2, 29, 13, 7, 9)
        );
        // Month and day overflow normalize as time.Date does.
        assert_eq!(Civil::at(2025, 13, 1, 0, 0, 0), at(2026, 1, 1, 0, 0));
        assert_eq!(Civil::at(2025, 2, 30, 0, 0, 0), at(2025, 3, 2, 0, 0));
    }

    #[test]
    fn every_minute_and_steps() {
        let t = at(2026, 11, 28, 10, 2);
        assert_eq!(next("* * * * *", t), at(2026, 11, 28, 10, 3));
        // Mid-minute: the next whole minute.
        assert_eq!(next("* * * * *", t + 30), at(2026, 11, 28, 10, 3));
        assert_eq!(next("*/5 * * * *", t), at(2026, 11, 28, 10, 5));
        assert_eq!(
            next("*/5 * * * *", at(2026, 11, 28, 10, 5)),
            at(2026, 11, 28, 10, 10)
        );
        // `n/step` runs from n to the maximum.
        assert_eq!(next("50/7 * * * *", t), at(2026, 11, 28, 10, 50));
        assert_eq!(
            next("50/7 * * * *", at(2026, 11, 28, 10, 57)),
            at(2026, 11, 28, 11, 50)
        );
        // Ranges with steps; lists.
        assert_eq!(next("10-30/10 * * * *", t), at(2026, 11, 28, 10, 10));
        assert_eq!(
            next("10-30/10 * * * *", at(2026, 11, 28, 10, 30)),
            at(2026, 11, 28, 11, 10)
        );
        assert_eq!(next("1,3,59 * * * *", t), at(2026, 11, 28, 10, 3));
        // Hours wrap into the next day.
        assert_eq!(next("0 9 * * *", t), at(2026, 11, 29, 9, 0));
        assert_eq!(next("30 6-16/4 * * *", t), at(2026, 11, 28, 10, 30));
        assert_eq!(
            next("30 6-16/4 * * *", at(2026, 11, 28, 14, 30)),
            at(2026, 11, 29, 6, 30)
        );
    }

    #[test]
    fn names_and_days() {
        // 2026-11-28 is a Saturday.
        let t = at(2026, 11, 28, 10, 2);
        assert_eq!(Civil::weekday(t), 6);
        assert_eq!(next("0 0 * * MON", t), at(2026, 11, 30, 0, 0));
        assert_eq!(next("0 0 * * mon-wed", t), at(2026, 11, 30, 0, 0));
        assert_eq!(next("0 0 * * 0", t), at(2026, 11, 29, 0, 0));
        assert_eq!(next("0 0 1 JAN *", t), at(2027, 1, 1, 0, 0));
        assert_eq!(next("0 0 * jan,Mar *", t), at(2027, 1, 1, 0, 0));
        // Day of month and day of week both restricted: either matches.
        // The 1st is a Tuesday (Dec 1); the next Monday is Nov 30.
        assert_eq!(next("0 0 1 * MON", t), at(2026, 11, 30, 0, 0));
        assert_eq!(
            next("0 0 1 * MON", at(2026, 11, 30, 0, 0)),
            at(2026, 12, 1, 0, 0)
        );
        // The 13th or a Friday: Friday Dec 4 comes first.
        assert_eq!(next("0 0 13 * 5", t), at(2026, 12, 4, 0, 0));
        // One of them `*`: only the other restricts.
        assert_eq!(next("0 0 13 * *", t), at(2026, 12, 13, 0, 0));
        assert_eq!(next("0 0 * * 5", t), at(2026, 12, 4, 0, 0));
        // `?` is `*`.
        assert_eq!(next("0 0 ? * 5", t), at(2026, 12, 4, 0, 0));
        // Leap day.
        assert_eq!(next("0 12 29 2 *", t), at(2028, 2, 29, 12, 0));
        // Never: February 31st.
        assert_eq!(parse_standard("59 23 31 2 *").unwrap().next(t), None);
    }

    #[test]
    fn descriptors() {
        let t = at(2026, 11, 28, 10, 2);
        assert_eq!(next("@hourly", t), at(2026, 11, 28, 11, 0));
        assert_eq!(next("@daily", t), at(2026, 11, 29, 0, 0));
        assert_eq!(next("@midnight", t), at(2026, 11, 29, 0, 0));
        assert_eq!(next("@weekly", t), at(2026, 11, 29, 0, 0));
        assert_eq!(next("@monthly", t), at(2026, 12, 1, 0, 0));
        assert_eq!(next("@yearly", t), at(2027, 1, 1, 0, 0));
        assert_eq!(next("@annually", t), at(2027, 1, 1, 0, 0));
        assert_eq!(next("@every 1h30m", t), t + 5400);
        assert_eq!(parse_standard("@every 1.5s"), Ok(Schedule::Every(1)));
        assert_eq!(parse_standard("@every 10ms"), Ok(Schedule::Every(1)));
        assert_eq!(parse_standard("@every -5m"), Ok(Schedule::Every(1)));
        assert_eq!(next("TZ=UTC 0 9 * * *", t), at(2026, 11, 29, 9, 0));
        assert_eq!(next("CRON_TZ=UTC @daily", t), at(2026, 11, 29, 0, 0));
    }

    #[test]
    fn invalid_schedules_say_what_upstream_says() {
        assert_eq!(err(""), "empty spec string");
        assert_eq!(err("a b"), "expected exactly 5 fields, found 2: [a b]");
        assert_eq!(
            err("* * * * * *"),
            "expected exactly 5 fields, found 6: [* * * * * *]"
        );
        assert_eq!(
            err("60 * * * *"),
            "end of range (60) above maximum (59): 60"
        );
        assert_eq!(
            err("* * 0 * *"),
            "beginning of range (0) below minimum (1): 0"
        );
        assert_eq!(
            err("5-1 * * * *"),
            "beginning of range (5) beyond end of range (1): 5-1"
        );
        assert_eq!(
            err("*/0 * * * *"),
            "step of range should be a positive number: */0"
        );
        assert_eq!(err("1-2-3 * * * *"), "too many hyphens: 1-2-3");
        assert_eq!(err("1/2/3 * * * *"), "too many slashes: 1/2/3");
        assert_eq!(
            err("x * * * *"),
            "failed to parse int from x: strconv.Atoi: parsing \"x\": invalid syntax"
        );
        assert_eq!(
            err("99999999999999999999 * * * *"),
            "failed to parse int from 99999999999999999999: strconv.Atoi: parsing \"99999999999999999999\": value out of range"
        );
        assert_eq!(
            err("* * * * MON-"),
            "failed to parse int from : strconv.Atoi: parsing \"\": invalid syntax"
        );
        assert_eq!(
            err("* * * FOO *"),
            "failed to parse int from FOO: strconv.Atoi: parsing \"FOO\": invalid syntax"
        );
        assert_eq!(err("@weekdays"), "unrecognized descriptor: @weekdays");
        assert_eq!(err("@every"), "unrecognized descriptor: @every");
        assert_eq!(
            err("@every 1x"),
            "failed to parse duration @every 1x: time: unknown unit \"x\" in duration \"1x\""
        );
        assert_eq!(
            err("@every 5"),
            "failed to parse duration @every 5: time: missing unit in duration \"5\""
        );
        assert_eq!(
            err("@every é"),
            "failed to parse duration @every é: time: invalid duration \"\\xc3\\xa9\""
        );
        assert_eq!(
            err("TZ=UTC"),
            "invalid schedule format: runtime error: slice bounds out of range [:-1]"
        );
        assert_eq!(
            err("CRON_TZ=Foo/Bar * * * * *"),
            "provided bad location Foo/Bar: unknown time zone Foo/Bar"
        );
        assert_eq!(
            err("TZ=a..b * * * * *"),
            "provided bad location a..b: time: invalid location name"
        );
        // Empty ranges are skipped: valid, and never fires.
        assert!(parse_standard(",, * * * *").is_ok());
        assert!(parse_standard("+5 * * * *").is_ok());
        assert_eq!(
            err("-5 * * * *"),
            "failed to parse int from : strconv.Atoi: parsing \"\": invalid syntax"
        );
    }
}
