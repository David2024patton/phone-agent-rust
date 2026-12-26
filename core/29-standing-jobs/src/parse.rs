//! Plain-words job creation, the MyCo shape: "every
//! Monday at 8, check my week and tell me what is
//! waiting." The schedule words come first, then the
//! task. The task becomes the job name and the body of a
//! new playbook the caller writes through the existing
//! playbook editor path; this file only reads the words.
//!
//! Grammar, deliberately small and strict:
//!
//! - an optional leading "every"
//! - a day part: "day" or "daily" for a daily job, or
//!   one or more weekday names (full or short, plural
//!   allowed) joined by commas or "and"
//! - "at" and a time: an hour, optional ":MM", optional
//!   "am" or "pm" (a bare hour reads as AM, the morning
//!   shape these jobs are dictated in, except 12 which
//!   reads as noon when no suffix is given is NOT
//!   assumed: a bare 12 reads as 12 AM is wrong too, so
//!   a bare hour from 1 to 11 reads AM, 12 reads PM
//!   noon, and 13 to 23 read as 24-hour times)
//! - the rest of the words are the task
//!
//! Anything outside this shape is refused in plain
//! words, never guessed at.

use crate::model::Schedule;

/// A parsed plain-words creation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedWords {
    /// The schedule the words named.
    pub schedule: Schedule,
    /// The task words, exactly as given after the
    /// schedule, trimmed.
    pub task: String,
    /// The job name: the task, capped.
    pub name: String,
    /// A playbook name slug built from the task.
    pub playbook_name: String,
}

/// One whitespace separated word and where it starts in
/// the original text, so the task can be sliced out of
/// the original words with their casing kept.
struct Token {
    text: String,
    start: usize,
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices() {
        if c.is_whitespace() {
            if let Some(s) = start.take() {
                out.push(Token {
                    text: text[s..i].to_owned(),
                    start: s,
                });
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        out.push(Token {
            text: text[s..].to_owned(),
            start: s,
        });
    }
    out
}

/// A token cleaned for matching: lowercase, with a
/// trailing comma removed.
fn clean(token: &Token) -> String {
    token.text.trim_end_matches(',').to_lowercase()
}

/// Weekday index for a day word, full or short, singular
/// or plural, or None when the word names no day.
fn weekday_word(word: &str) -> Option<u8> {
    let w = word.strip_suffix('s').unwrap_or(word);
    match w {
        "monday" | "mon" => Some(0),
        "tuesday" | "tue" | "tues" => Some(1),
        "wednesday" | "wed" => Some(2),
        "thursday" | "thu" | "thur" | "thurs" => Some(3),
        "friday" | "fri" => Some(4),
        "saturday" | "sat" => Some(5),
        "sunday" | "sun" => Some(6),
        _ => None,
    }
}

/// Parse a time token pair: the time word itself and an
/// optional following "am" or "pm" token. Returns the
/// minute of day and how many tokens were used.
fn parse_time(tokens: &[Token], at: usize) -> Option<(u32, usize)> {
    let word = clean(tokens.get(at)?);
    let (core, mut suffix) = if let Some(rest) = word.strip_suffix("am") {
        (rest, Some("am"))
    } else if let Some(rest) = word.strip_suffix("pm") {
        (rest, Some("pm"))
    } else {
        (word.as_str(), None)
    };
    let mut used = 1;
    if suffix.is_none() {
        if let Some(next) = tokens.get(at + 1) {
            let n = clean(next);
            if n == "am" || n == "pm" {
                suffix = Some(if n == "am" { "am" } else { "pm" });
                used = 2;
            }
        }
    }
    let (hour_s, minute_s) = match core.split_once(':') {
        Some((h, m)) => (h, m),
        None => (core, "0"),
    };
    let hour: u32 = hour_s.parse().ok()?;
    let minute: u32 = minute_s.parse().ok()?;
    if minute > 59 {
        return None;
    }
    let hour24 = match suffix {
        Some("am") => {
            if hour == 0 || hour > 12 {
                return None;
            }
            hour % 12
        }
        Some("pm") => {
            if hour == 0 || hour > 12 {
                return None;
            }
            (hour % 12) + 12
        }
        None => {
            if hour > 23 {
                return None;
            }
            if hour == 12 {
                12 // a bare 12 reads as noon
            } else {
                hour
            }
        }
        Some(_) => return None,
    };
    Some((hour24 * 60 + minute, used))
}

/// Build a playbook name slug from task words: lowercase
/// letters, digits, and dashes, at most six words.
pub fn slugify(task: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for word in task.split_whitespace() {
        let slug: String = word
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_lowercase();
        if !slug.is_empty() {
            words.push(slug);
        }
        if words.len() == 6 {
            break;
        }
    }
    let joined = words.join("-");
    let capped: String = joined.chars().take(48).collect();
    let trimmed = capped.trim_end_matches('-');
    if trimmed.is_empty() {
        "standing-job".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Parse plain-words creation text. `name_max_chars` and
/// `task_max_chars` are the named settings caps from
/// 01-config, passed in by the caller.
pub fn parse_plain_words(
    text: &str,
    name_max_chars: usize,
    task_max_chars: usize,
) -> Result<ParsedWords, String> {
    let toks = tokens(text);
    if toks.is_empty() {
        return Err("Say the job like this: every Monday at 8, check my week.".to_owned());
    }
    let mut i = 0;
    if clean(&toks[i]) == "every" {
        i += 1;
    }
    // Day part.
    let mut days: Vec<u8> = Vec::new();
    let mut daily = false;
    loop {
        let Some(tok) = toks.get(i) else {
            return Err("The words ended before the schedule was complete. Say the day, then at, then the time.".to_owned());
        };
        let word = clean(tok);
        if word == "day" || word == "daily" {
            daily = true;
            i += 1;
            break;
        }
        if word == "and" {
            i += 1;
            continue;
        }
        match weekday_word(&word) {
            Some(day) => {
                if !days.contains(&day) {
                    days.push(day);
                }
                i += 1;
            }
            None => break,
        }
    }
    if !daily && days.is_empty() {
        return Err(
            "The schedule needs a day: every day, or weekday names like Monday. Say it like: every Monday at 8, check my week."
                .to_owned(),
        );
    }
    // "at".
    match toks.get(i) {
        Some(tok) if clean(tok) == "at" => i += 1,
        _ => {
            return Err(
                "The schedule needs the word at before the time, like: every Monday at 8, check my week."
                    .to_owned(),
            )
        }
    }
    // Time.
    let Some((minute_of_day, used)) = parse_time(&toks, i) else {
        return Err("The time could not be read. Use an hour like 8, 8:30, or 8 pm.".to_owned());
    };
    i += used;
    // Task: the rest of the original text from the next
    // token on, with a leading comma or the word "to"
    // left behind.
    let task_start = toks.get(i).map(|t| t.start).unwrap_or(text.len());
    let mut task = text[task_start..]
        .trim()
        .trim_start_matches(',')
        .trim()
        .to_owned();
    if let Some(rest) = task.strip_prefix("to ") {
        task = rest.trim().to_owned();
    }
    if task.is_empty() {
        return Err(
            "The job needs its task after the time, like: every Monday at 8, check my week."
                .to_owned(),
        );
    }
    if task.chars().count() > task_max_chars {
        return Err(format!(
            "The task is too long: it runs past the {task_max_chars} character cap."
        ));
    }
    days.sort_unstable();
    let schedule = if daily {
        Schedule::Daily { minute_of_day }
    } else {
        Schedule::Weekly {
            minute_of_day,
            days: days.clone(),
        }
    };
    let name: String = task.chars().take(name_max_chars).collect();
    Ok(ParsedWords {
        schedule,
        playbook_name: slugify(&task),
        name,
        task,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn myco_shape() {
        let p = parse_plain_words(
            "every Monday at 8, check my week and tell me what is waiting",
            80,
            500,
        )
        .expect("parse");
        assert_eq!(
            p.schedule,
            Schedule::Weekly {
                minute_of_day: 480,
                days: vec![0]
            }
        );
        assert_eq!(p.task, "check my week and tell me what is waiting");
        assert_eq!(p.name, "check my week and tell me what is waiting");
        assert_eq!(p.playbook_name, "check-my-week-and-tell-me");
    }

    #[test]
    fn daily_and_multi_day() {
        let p =
            parse_plain_words("every day at 7:30, look at my approvals", 80, 500).expect("parse");
        assert_eq!(p.schedule, Schedule::Daily { minute_of_day: 450 });
        let p = parse_plain_words(
            "Every Monday and Wednesday at 9:15 pm, tidy the downloads",
            80,
            500,
        )
        .expect("parse");
        assert_eq!(
            p.schedule,
            Schedule::Weekly {
                minute_of_day: 21 * 60 + 15,
                days: vec![0, 2]
            }
        );
        assert_eq!(p.task, "tidy the downloads");
    }

    #[test]
    fn refusals_are_plain() {
        assert!(parse_plain_words("check my week", 80, 500).is_err());
        assert!(parse_plain_words("every Monday, check my week", 80, 500).is_err());
        assert!(parse_plain_words("every Monday at 8", 80, 500).is_err());
        assert!(parse_plain_words("every Monday at 25, x", 80, 500).is_err());
        assert!(parse_plain_words("", 80, 500).is_err());
    }

    #[test]
    fn slug_fallback() {
        assert_eq!(slugify("!!! ???"), "standing-job");
        assert_eq!(slugify("Check MY Week!"), "check-my-week");
    }
}
