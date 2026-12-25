//! Job search: postings from Reed (with the person's own key) and from lists that they import, scored by plain rules that anyone
//! can follow. No model takes part. All text of a posting comes from strangers.
use crate::{
    app::S,
    auth::User,
    data,
    db::{new_id, now},
    err::{R, bad, gone},
    http::Body,
    keys::sha,
    llm::s,
};
use axum::{
    Json,
    extract::{Path, State},
    http::header,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    sync::LazyLock,
};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Search {
    pub titles: Vec<String>,
    pub skills: Vec<String>,
    pub excluded: Vec<String>,
    pub location: String,
    pub radius_miles: i64,
    pub posted_within_days: i64,
    pub employment_types: Vec<String>,
    pub work_modes: Vec<String>,
    pub min_salary: i64,
    pub min_day_rate: i64,
    pub min_contract_months: i64,
}
impl Default for Search {
    fn default() -> Self {
        Self {
            titles: vec![],
            skills: vec![],
            excluded: vec![],
            location: String::new(),
            radius_miles: 30,
            posted_within_days: 7,
            employment_types: vec![],
            work_modes: vec![],
            min_salary: 0,
            min_day_rate: 0,
            min_contract_months: 0,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Schedule {
    pub enabled: bool,
    pub time: String,
    pub time_zone: String,
}
impl Default for Schedule {
    fn default() -> Self {
        Self {
            enabled: false,
            time: "08:00".into(),
            time_zone: "Europe/London".into(),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Posting {
    pub source: String,
    pub external_id: String,
    pub title: String,
    pub company: String,
    pub location: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub employment_type: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub work_mode: String,
    #[serde(skip_serializing_if = "zero")]
    pub salary_min: i64,
    #[serde(skip_serializing_if = "zero")]
    pub salary_max: i64,
    #[serde(skip_serializing_if = "zero")]
    pub day_rate_min: i64,
    #[serde(skip_serializing_if = "zero")]
    pub day_rate_max: i64,
    #[serde(skip_serializing_if = "zero")]
    pub contract_months: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub posted: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}
fn zero(n: &i64) -> bool {
    *n == 0
}

impl Search {
    pub fn clean(mut self) -> R<Self> {
        fn list(name: &str, v: &mut Vec<String>, most: usize) -> R<()> {
            let mut out: Vec<String> = vec![];
            for x in v
                .iter()
                .map(|x| x.split_whitespace().collect::<Vec<_>>().join(" "))
            {
                if x.is_empty() || out.iter().any(|o| o.to_lowercase() == x.to_lowercase()) {
                    continue;
                }
                if x.chars().count() > 80 {
                    return Err(bad(format!(
                        "Each of the {name} can have at most 80 characters."
                    )));
                }
                out.push(x);
            }
            if out.len() > most {
                return Err(bad(format!("At most {most} {name}.")));
            }
            *v = out;
            Ok(())
        }
        list("job titles", &mut self.titles, 5)?;
        list("skills", &mut self.skills, 40)?;
        list("excluded words", &mut self.excluded, 40)?;
        list("employment types", &mut self.employment_types, 4)?;
        list("work modes", &mut self.work_modes, 3)?;
        self.location = self
            .location
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if self.location.chars().count() > 80 {
            return Err(bad("The location is too long."));
        }
        if !(0..=200).contains(&self.radius_miles) {
            return Err(bad("The distance must be 0 to 200 miles."));
        }
        if !(1..=60).contains(&self.posted_within_days) {
            return Err(bad("Choose 1 to 60 days for the age of a posting."));
        }
        if !(0..=10_000_000).contains(&self.min_salary)
            || !(0..=100_000).contains(&self.min_day_rate)
            || !(0..=120).contains(&self.min_contract_months)
        {
            return Err(bad("The lowest pay or contract length is out of range."));
        }
        if self
            .employment_types
            .iter()
            .any(|t| !["permanent", "contract", "temporary", "part-time"].contains(&t.as_str()))
        {
            return Err(bad("Unknown employment type."));
        }
        if self
            .work_modes
            .iter()
            .any(|t| !["remote", "hybrid", "office"].contains(&t.as_str()))
        {
            return Err(bad("Unknown work mode."));
        }
        Ok(self)
    }
    fn title_fits(&self, title: &str) -> bool {
        let t = title.to_lowercase();
        self.titles.iter().any(|w| {
            let w = w.to_lowercase();
            let mut it = w.split_whitespace().peekable();
            it.peek().is_some() && it.all(|x| has(&t, x))
        })
    }
    /// Why a posting does not fit. What a posting does not state never rules it out.
    pub fn reject(&self, p: &Posting, now: DateTime<Utc>) -> Option<&'static str> {
        let text = format!(
            "{}\n{}\n{}\n{}",
            p.title, p.company, p.location, p.description
        )
        .to_lowercase();
        if self.excluded.iter().any(|w| has(&text, &w.to_lowercase())) {
            return Some("excluded word");
        }
        if p.posted
            .is_some_and(|d| now - d > Duration::days(self.posted_within_days + 1))
        {
            return Some("too old");
        }
        if !self.titles.is_empty()
            && !self.title_fits(&p.title)
            && !self.titles.iter().any(|t| has(&text, &t.to_lowercase()))
        {
            return Some("another job title");
        }
        if !self.employment_types.is_empty()
            && !p.employment_type.is_empty()
            && !self.employment_types.contains(&p.employment_type)
        {
            return Some("another employment type");
        }
        if !self.work_modes.is_empty()
            && !p.work_mode.is_empty()
            && !self.work_modes.contains(&p.work_mode)
        {
            return Some("another work mode");
        }
        if self.min_day_rate > 0 && p.day_rate_max > 0 && p.day_rate_max < self.min_day_rate {
            return Some("day rate too low");
        }
        if self.min_contract_months > 0
            && p.contract_months > 0
            && p.contract_months < self.min_contract_months
        {
            return Some("contract too short");
        }
        if self.min_salary > 0 && p.salary_max > 0 && p.salary_max < self.min_salary {
            return Some("salary too low");
        }
        None
    }
    /// Up to 80 points for what the job has in common with the CV and the skills, 15 for the title and 5 for showing its pay.
    pub fn score(&self, p: &Posting, cv: &HashSet<String>) -> Match {
        let mut m = Match {
            score: 50,
            ..Default::default()
        };
        let text = format!("{}\n{}", p.title, p.description);
        let low = text.to_lowercase();
        let skills: Vec<&String> = self
            .skills
            .iter()
            .filter(|k| has(&low, &k.to_lowercase()))
            .collect();
        if !cv.is_empty() || !self.skills.is_empty() {
            let words = keywords(&text);
            let common = words.iter().filter(|w| cv.contains(*w)).count() as i64;
            // A long description must not lose against a short one, so at most 30 words are expected to match.
            let share =
                |part: i64, whole: i64, most: i64| (part * 80 / whole.min(most).max(1)).min(80);
            m.score = if cv.is_empty() {
                0
            } else {
                share(common, words.len() as i64, 30)
            };
            if !self.skills.is_empty() {
                m.score = m
                    .score
                    .max(share(skills.len() as i64, self.skills.len() as i64, 6));
            }
            if !skills.is_empty() {
                m.reasons.push(format!(
                    "Skills: {}",
                    skills
                        .iter()
                        .take(8)
                        .map(|k| k.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if common >= 8 {
                m.reasons
                    .push(format!("{common} words in common with your CV"));
            }
        }
        if self.title_fits(&p.title) {
            m.score += 15;
            m.reasons.push("The title fits".into());
        }
        if p.salary_min + p.salary_max + p.day_rate_min + p.day_rate_max > 0 {
            m.score += 5;
            m.reasons.push("The pay is shown".into());
        } else {
            m.risks.push("The pay is not shown".into());
        }
        if p.work_mode.is_empty() {
            m.risks.push("The work mode is not stated".into());
        }
        if p.employment_type.is_empty() && !self.employment_types.is_empty() {
            m.risks.push("The employment type is not stated".into());
        }
        m.recommended = m.score >= 55 && !m.reasons.is_empty();
        m
    }
}
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Match {
    pub score: i64,
    pub recommended: bool,
    pub reasons: Vec<String>,
    pub risks: Vec<String>,
}

/// Whether a term occurs as a whole word, so "go" is not in "google" and "c" is not in "c++".
pub fn has(text: &str, term: &str) -> bool {
    let (Some(first), Some(last)) = (term.chars().next(), term.chars().next_back()) else {
        return false;
    };
    text.match_indices(term).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + term.len()..].chars().next();
        !(first.is_alphanumeric() && before.is_some_and(char::is_alphanumeric))
            && !(last.is_alphanumeric()
                && after.is_some_and(|c| c.is_alphanumeric() || c == '+' || c == '#'))
    })
}
static COMMON: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    "that this will have from your with they been also into which their more role work team teams skills experience working including required ability knowledge strong excellent good great looking seeking candidate applicant must should would about years year company business join within across other such help support using used well time based over what when where there these those than then them some very only each both many make able like need just being were please apply opportunity salary benefits".split_whitespace().collect()
});
pub fn keywords(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#')
        .filter(|w| w.chars().count() > 3 && !COMMON.contains(w))
        .map(str::to_string)
        .collect()
}
fn mode_in(t: &str) -> &'static str {
    let t = t.to_lowercase();
    if has(&t, "hybrid") {
        "hybrid"
    } else if has(&t, "remote") || has(&t, "work from home") {
        "remote"
    } else if ["office", "on-site", "onsite", "on site"]
        .iter()
        .any(|w| has(&t, w))
    {
        "office"
    } else {
        ""
    }
}
fn kind_in(t: &str) -> &'static str {
    let t = t.to_lowercase();
    if t.contains("contract") {
        "contract"
    } else if t.contains("temp") {
        "temporary"
    } else if t.contains("part") {
        "part-time"
    } else if t.contains("permanent") || t.contains("full") {
        "permanent"
    } else {
        ""
    }
}
fn whole(v: &Value) -> i64 {
    v.as_f64()
        .filter(|n| *n > 0.0 && *n <= 1e8)
        .map_or(0, |n| n as i64)
}
fn tidy(mut p: Posting) -> Posting {
    let plain = |t: &str, most: usize| {
        let t = crate::fetch::html_text(t)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if t.chars().count() > most {
            t.chars().take(most).collect::<String>() + "…"
        } else {
            t
        }
    };
    p.title = plain(&p.title, 200);
    p.company = plain(&p.company, 200);
    p.location = plain(&p.location, 200);
    p.description = plain(&p.description, 6000);
    if p.work_mode.is_empty() {
        p.work_mode = mode_in(&format!("{} {}", p.title, p.location)).into();
    }
    if p.work_mode.is_empty() {
        let m = mode_in(&p.description);
        if m != "office" {
            p.work_mode = m.into();
        }
    } // "our office" says nothing about the job
    if p.employment_type.is_empty()
        && (p.day_rate_max > 0
            || p.contract_months > 0
            || format!("{} {}", p.title, p.description)
                .to_lowercase()
                .contains("ir35"))
    {
        p.employment_type = "contract".into();
    }
    p
}
fn web(u: &str) -> bool {
    u.len() <= 1000
        && url::Url::parse(u).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host_str().is_some()
                && u.username().is_empty()
        })
}

pub fn parse_import(v: &Value, now: DateTime<Utc>) -> R<(Vec<Posting>, usize)> {
    let list = v
        .as_array()
        .or(v["jobs"].as_array())
        .ok_or_else(|| bad("This is not JSON with a list of jobs."))?;
    if list.is_empty() {
        return Err(bad("There are no jobs in it."));
    }
    if list.len() > 1000 {
        return Err(bad("At most 1000 jobs at once."));
    }
    let (mut out, mut skipped, mut seen): (Vec<Posting>, usize, HashSet<String>) =
        (vec![], 0, HashSet::new());
    for j in list {
        let first = |keys: &[&str]| {
            keys.iter()
                .map(|k| s(&j[*k]).trim().to_string())
                .find(|x| !x.is_empty())
                .unwrap_or_default()
        };
        let mut p = tidy(Posting {
            source: "import".into(),
            external_id: first(&["jobId", "jobkey", "jk"]),
            title: first(&["title", "jobTitle"]),
            company: first(&["company", "companyName"]),
            location: first(&["location", "formattedLocation"]),
            url: first(&["url", "jobUrl"]),
            employment_type: kind_in(&first(&["employmentType"])).into(),
            work_mode: mode_in(&first(&["workMode"])).into(),
            salary_min: whole(&j["salaryMin"]),
            salary_max: whole(&j["salaryMax"]),
            day_rate_min: whole(&j["dayRateMin"]),
            day_rate_max: whole(&j["dayRateMax"]),
            contract_months: whole(&j["contractMonths"]),
            posted: Some(now),
            description: first(&["description", "jobDescription", "snippet"]),
        });
        if p.title.is_empty() || p.company.is_empty() {
            skipped += 1;
            continue;
        }
        if !web(&p.url) {
            let k = first(&["jobkey", "jk"]);
            p.url = if k.is_empty() || !k.chars().all(|c| c.is_ascii_alphanumeric()) {
                String::new()
            } else {
                format!("https://uk.indeed.com/viewjob?jk={k}")
            };
        }
        if p.external_id.is_empty() || p.external_id.len() > 200 {
            p.external_id = sha(format!("{}|{}|{}", p.title, p.company, p.location).to_lowercase())
                [..24]
                .into();
        }
        let d = first(&["postedDate"]);
        if let Some(t) = DateTime::parse_from_rfc3339(&d)
            .ok()
            .map(|t| t.to_utc())
            .or_else(|| {
                NaiveDate::parse_from_str(d.get(..10).unwrap_or(""), "%Y-%m-%d")
                    .ok()
                    .and_then(|d| d.and_hms_opt(0, 0, 0))
                    .map(|d| d.and_utc())
            })
            .filter(|t| *t <= now)
        {
            p.posted = Some(t);
        }
        if seen.insert(p.external_id.clone()) {
            out.push(p);
        } else {
            skipped += 1;
        }
    }
    if out.is_empty() {
        return Err(bad("None of the jobs has a title and a company."));
    }
    Ok((out, skipped))
}

/// Asks Reed for each job title. The key goes only to Reed.
async fn reed(key: &str, q: &Search) -> Result<Vec<Posting>, String> {
    let base = std::env::var("EOMARA_REED_URL")
        .unwrap_or_else(|_| "https://www.reed.co.uk/api/1.0".into());
    let titles = if q.titles.is_empty() {
        vec![
            q.skills
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join(" "),
        ]
    } else {
        q.titles.clone()
    };
    if titles[0].is_empty() {
        return Err("add a job title or a skill to search for".into());
    }
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "no connection")?;
    let (mut out, mut seen): (Vec<Posting>, HashSet<String>) = (vec![], HashSet::new());
    for t in titles {
        let mut u = url::Url::parse(&format!("{base}/search")).map_err(|_| "bad address")?;
        u.query_pairs_mut()
            .append_pair("keywords", &t)
            .append_pair("resultsToTake", "100");
        if !q.location.is_empty() {
            u.query_pairs_mut()
                .append_pair("locationName", &q.location)
                .append_pair("distanceFromLocation", &q.radius_miles.to_string());
        }
        let r = http
            .get(u)
            .basic_auth(key, Some(""))
            .send()
            .await
            .map_err(|_| "Reed could not be reached")?;
        match r.status().as_u16() {
            200 => {}
            401 | 403 => return Err("Reed did not accept the key".into()),
            n => return Err(format!("Reed answered with status {n}")),
        }
        let v: Value = r
            .json()
            .await
            .map_err(|_| "the answer of Reed could not be read")?;
        for j in v["results"].as_array().into_iter().flatten() {
            let id = j["jobId"].as_i64().unwrap_or(0);
            if id == 0 || s(&j["jobTitle"]).is_empty() || !seen.insert(id.to_string()) {
                continue;
            }
            let (lo, hi, pay, kind) = (
                whole(&j["minimumSalary"]),
                whole(&j["maximumSalary"]),
                s(&j["salaryType"]).to_lowercase(),
                s(&j["contractType"]).to_lowercase(),
            );
            let day = pay.contains("day");
            let year = pay.is_empty() || pay.contains("annum") || pay.contains("year"); // pay by the hour or week cannot be compared with either
            let link = s(&j["jobUrl"]);
            let own = url::Url::parse(&link).is_ok_and(|u| {
                u.scheme() == "https"
                    && u.host_str()
                        .is_some_and(|h| h == "reed.co.uk" || h.ends_with(".reed.co.uk"))
            });
            let date = [&j["datePosted"], &j["date"]]
                .iter()
                .find_map(|d| NaiveDate::parse_from_str(d.as_str()?, "%d/%m/%Y").ok())
                .and_then(|d| d.and_hms_opt(0, 0, 0))
                .map(|d| d.and_utc());
            out.push(tidy(Posting {
                source: "reed".into(),
                external_id: id.to_string(),
                title: s(&j["jobTitle"]),
                company: s(&j["employerName"]),
                location: s(&j["locationName"]),
                url: if own {
                    link
                } else {
                    format!("https://www.reed.co.uk/jobs/{id}")
                },
                employment_type: if j["partTime"] == true
                    && j["fullTime"] != true
                    && !kind.contains("contract")
                    && !kind.contains("temp")
                {
                    "part-time"
                } else {
                    kind_in(&kind)
                }
                .into(),
                salary_min: if year { lo } else { 0 },
                salary_max: if year { hi } else { 0 },
                day_rate_min: if day { lo } else { 0 },
                day_rate_max: if day { hi } else { 0 },
                posted: date,
                description: s(&j["jobDescription"]),
                ..Default::default()
            }));
        }
    }
    Ok(out)
}

// ---- the daily time ----
impl Schedule {
    pub fn parts(&self) -> R<(NaiveTime, Tz)> {
        Ok((
            NaiveTime::parse_from_str(&self.time, "%H:%M")
                .map_err(|_| bad("The time must look like 09:30."))?,
            self.time_zone
                .parse()
                .map_err(|_| bad("Unknown time zone."))?,
        ))
    }
    fn at(day: NaiveDate, t: NaiveTime, z: Tz) -> DateTime<Utc> {
        // An hour that the clock skips has no such moment, so the first one after it counts.
        (0..180)
            .find_map(|m| {
                z.from_local_datetime(&(day.and_time(t) + Duration::minutes(m)))
                    .earliest()
            })
            .map_or_else(Utc::now, |d| d.to_utc())
    }
    pub fn next(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let (t, z) = self.parts().ok().filter(|_| self.enabled)?;
        let today = now.with_timezone(&z).date_naive();
        (0..3)
            .map(|d| Self::at(today + Duration::days(d), t, z))
            .find(|x| *x > now)
    }
    /// The run of today, when its time has come. A Mac that slept catches up within twelve hours.
    pub fn due(&self, now: DateTime<Utc>) -> Option<String> {
        let (t, z) = self.parts().ok().filter(|_| self.enabled)?;
        let today = now.with_timezone(&z).date_naive();
        let at = Self::at(today, t, z);
        (at <= now && now - at < Duration::hours(12)).then(|| {
            format!(
                "{:04}-{:02}-{:02}",
                today.year(),
                today.month(),
                today.day()
            )
        })
    }
}

// ---- state and runs ----
struct St {
    search: Search,
    schedule: Schedule,
    cv: Option<String>,
    key: Option<String>,
    last_day: Option<String>,
    mail: bool,
}
fn load(app: &S, user: &str) -> R<St> {
    let r = app
        .db
        .row(
            "SELECT search,schedule,cv_file,key_box,last_day,mail_digest AS \"mail!b\" FROM job_state WHERE user_id=?1",
            [user],
        )?
        .unwrap_or_default();
    Ok(St {
        search: serde_json::from_str(r["search"].as_str().unwrap_or("{}")).unwrap_or_default(),
        schedule: serde_json::from_str(r["schedule"].as_str().unwrap_or("{}")).unwrap_or_default(),
        cv: r["cv_file"].as_str().map(str::to_string),
        key: r["key_box"].as_str().and_then(|k| app.seal.unseal(k).ok()),
        last_day: r["last_day"].as_str().map(str::to_string),
        mail: r["mail"] == true,
    })
}
fn ensure(app: &S, user: &str) -> R<()> {
    app.db.exec(
        "INSERT OR IGNORE INTO job_state(user_id,search,schedule) VALUES(?1,?2,?3)",
        (
            user,
            json!(Search::default()).to_string(),
            json!(Schedule::default()).to_string(),
        ),
    )?;
    Ok(())
}
const RUN: &str = "SELECT id,day,status,data AS \"data!j\",started_at,finished_at FROM job_runs";
fn flat(mut r: Value) -> Value {
    if let Value::Object(d) = r["data"].take() {
        r.as_object_mut().unwrap().remove("data");
        for (k, v) in d {
            r[k] = v;
        }
    }
    r
}

pub async fn state(State(app): State<S>, u: User) -> R<Json<Value>> {
    let st = load(&app, &u.id)?;
    let cv = match &st.cv {
        Some(id) => app.db.row(
            "SELECT id,name FROM files WHERE id=?1 AND user_id=?2",
            (id, &u.id),
        )?,
        None => None,
    };
    let runs: Vec<Value> = app
        .db
        .rows(
            &format!("{RUN} WHERE user_id=?1 ORDER BY started_at DESC LIMIT 30"),
            [&u.id],
        )?
        .into_iter()
        .map(flat)
        .collect();
    Ok(Json(
        json!({ "search": st.search, "schedule": st.schedule, "mail_digest": st.mail, "can_mail": true, "mail_leaves": crate::mail::leaves(&app.cfg), "has_key": st.key.is_some(), "can_keep_key": true, "cv": cv, "next_run": st.schedule.next(Utc::now()), "runs": runs }),
    ))
}
pub async fn settings(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let search: Search = serde_json::from_value::<Search>(b.0["search"].clone())
        .map_err(|_| bad("The search is not valid."))?
        .clean()?;
    let schedule: Schedule = if b.has("schedule") {
        serde_json::from_value(b.0["schedule"].clone())
            .map_err(|_| bad("The schedule is not valid."))?
    } else {
        load(&app, &u.id)?.schedule
    };
    schedule.parts()?;
    ensure(&app, &u.id)?;
    app.db.exec(
        "UPDATE job_state SET search=?2,schedule=?3,mail_digest=coalesce(?4,mail_digest) WHERE user_id=?1",
        (
            &u.id,
            json!(search).to_string(),
            json!(schedule).to_string(),
            b.0["mail_digest"].as_bool(),
        ),
    )?;
    state(State(app), u).await
}
pub async fn search_now(app: &S, user: &str, day: Option<&str>) -> R<Value> {
    let st = load(app, user)?;
    if st.key.is_none()
        && app.db.int(
            "SELECT COUNT(*) FROM job_listings WHERE user_id=?1 AND source='import'",
            [user],
        )? == 0
    {
        return Err(bad(
            "There is nothing to search yet. Add your Reed key, or import a list of jobs.",
        ));
    }
    let (id, begun) = (new_id(), now());
    let mut sources = vec![];
    let mut list: Vec<Posting> = vec![];
    match &st.key {
        Some(k) => match reed(k, &st.search).await {
            Ok(l) => { sources.push(json!({ "source": "reed", "status": "ok", "found": l.len() })); list.extend(l); }
            Err(e) => { tracing::warn!(event = "job_source_failed", detail = %e, "reed"); sources.push(json!({ "source": "reed", "status": "failed", "found": 0, "note": e })); }
        },
        None => sources.push(json!({ "source": "reed", "status": "off", "found": 0, "note": "There is no key for Reed." })),
    }
    app.db.tx(|t| { for p in &list { t.execute("INSERT INTO job_listings(id,user_id,source,external_id,posting,created_at) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(user_id,source,external_id) DO UPDATE SET posting=excluded.posting", (new_id(), user, &p.source, &p.external_id, json!(p).to_string(), now()))?; } Ok(()) })?;
    let found: HashSet<&str> = list.iter().map(|p| p.external_id.as_str()).collect();
    let rows = app.db.rows("SELECT id,source,external_id,posting AS \"posting!j\",state,seen AS \"seen!b\" FROM job_listings WHERE user_id=?1", [user])?;
    let imported = rows.iter().filter(|r| r["source"] == "import").count();
    sources.push(json!({ "source": "import", "status": if imported > 0 { "ok" } else { "off" }, "found": imported }));
    let cv = match &st.cv {
        Some(f) => keywords(
            &app.db
                .text(
                    "SELECT text FROM files WHERE id=?1 AND user_id=?2",
                    (f, user),
                )?
                .unwrap_or_default(),
        ),
        None => HashSet::new(),
    };
    let mut rejected: BTreeMap<&str, i64> = BTreeMap::new();
    let mut results: Vec<Value> = vec![];
    for r in &rows {
        if r["source"] == "reed" && !found.contains(r["external_id"].as_str().unwrap_or("")) {
            continue;
        }
        let p: Posting = serde_json::from_value(r["posting"].clone()).unwrap_or_default();
        if let Some(why) = st.search.reject(&p, Utc::now()) {
            *rejected.entry(why).or_insert(0) += 1;
            continue;
        }
        let m = st.search.score(&p, &cv);
        let mut v = json!({ "id": r["id"], "state": r["state"], "is_new": r["seen"] == false, "posting": p });
        if let Value::Object(o) = json!(m) {
            for (k, x) in o {
                v[k] = x;
            }
        }
        results.push(v);
    }
    results.sort_by_key(|r| {
        (
            std::cmp::Reverse(r["score"].as_i64()),
            r["is_new"] != true,
            std::cmp::Reverse(s(&r["posting"]["posted"])),
        )
    });
    let good = |r: &&Value| r["recommended"] == true;
    let fresh: Vec<&Value> = results
        .iter()
        .filter(good)
        .filter(|r| r["is_new"] == true && r["state"] != "hidden")
        .collect();
    let mail = if !st.mail || fresh.is_empty() {
        "off"
    } else {
        let subject = format!(
            "{} new job{} for you",
            fresh.len(),
            if fresh.len() == 1 { "" } else { "s" }
        );
        match crate::mail::post(app, user, &subject, &digest(&fresh)).await {
            Ok(()) => "sent",
            Err(_) => "failed",
        }
    };
    let data = json!({ "sources": sources, "rejected": rejected, "matched": results.len(), "recommended": results.iter().filter(good).count(), "fresh": fresh.len(), "mail": mail });
    let failed = sources.iter().any(|x| x["status"] == "failed") && results.is_empty();
    app.db.exec("INSERT INTO job_runs(id,user_id,day,status,data,results,started_at,finished_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)", (&id, user, day, if failed { "failed" } else { "done" }, data.to_string(), json!(results).to_string(), begun, now()))?;
    for r in results.iter().filter(good) {
        app.db
            .exec("UPDATE job_listings SET seen=1 WHERE id=?1", [s(&r["id"])])?;
    }
    if !fresh.is_empty() {
        app.notify(
            user,
            "jobs",
            &format!(
                "{} new job{} for you",
                fresh.len(),
                if fresh.len() == 1 { "" } else { "s" }
            ),
            &fresh
                .iter()
                .take(5)
                .map(|r| {
                    format!(
                        "{}, {}",
                        s(&r["posting"]["title"]),
                        s(&r["posting"]["company"])
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Some(("jobs", &id)),
        );
    }
    Ok(flat(
        app.db
            .row(&format!("{RUN} WHERE id=?1"), [&id])?
            .unwrap_or_default(),
    ))
}
/// The new recommended jobs as plain words, best first.
fn digest(list: &[&Value]) -> String {
    let mut out = String::new();
    for r in list.iter().take(20) {
        let p = &r["posting"];
        out += &format!("{} ({} points)\n", s(&p["title"]), r["score"]);
        for x in ["company", "location", "url"] {
            if let Some(t) = p[x].as_str().filter(|t| !t.is_empty()) {
                out += &format!("{t}\n");
            }
        }
        out.push('\n');
    }
    if list.len() > 20 {
        out += &format!("And {} more.\n\n", list.len() - 20);
    }
    out + "The whole report is in the app, under More, Job search.\n"
}
pub async fn run_now(State(app): State<S>, u: User) -> R<Json<Value>> {
    ensure(&app, &u.id)?;
    Ok(Json(search_now(&app, &u.id, None).await?))
}
fn one(app: &S, user: &str, id: &str) -> R<(Value, Vec<Value>)> {
    let r = app
        .db
        .row(&format!("{RUN} WHERE id=?1 AND user_id=?2"), (id, user))?
        .ok_or_else(|| gone("search"))?;
    let mut list: Vec<Value> = app
        .db
        .text("SELECT results FROM job_runs WHERE id=?1", [id])?
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    for x in &mut list {
        if let Some(st) = app
            .db
            .text("SELECT state FROM job_listings WHERE id=?1", [s(&x["id"])])?
        {
            x["state"] = json!(st);
        }
    }
    Ok((flat(r), list))
}
pub async fn run(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Json<Value>> {
    let (r, l) = one(&app, &u.id, &id)?;
    Ok(Json(json!({ "run": r, "results": l })))
}
/// Scores one posting without keeping it, with the search of the request or else the saved one.
pub async fn score_one(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let search = if b.0["search"].is_object() {
        serde_json::from_value::<Search>(b.0["search"].clone())
            .map_err(|_| bad("The search is not valid."))?
            .clean()?
    } else {
        load(&app, &u.id)?.search
    };
    let (list, _) = parse_import(&json!({ "jobs": [b.0["posting"]] }), Utc::now())?;
    let p = list
        .first()
        .ok_or_else(|| bad("The posting needs a title and a company."))?;
    let mut v = json!(search.score(p, &HashSet::new()));
    v["rejected"] = json!(search.reject(p, Utc::now()));
    if !v["rejected"].is_null() {
        v["recommended"] = json!(false);
    }
    Ok(Json(v))
}
pub async fn listing(
    State(app): State<S>,
    u: User,
    Path(id): Path<String>,
    b: Body,
) -> R<Json<Value>> {
    let st = b.str("state");
    if !["new", "saved", "applied", "hidden"].contains(&st.as_str()) {
        return Err(bad("The state must be new, saved, applied or hidden."));
    }
    if app.db.exec(
        "UPDATE job_listings SET state=?3 WHERE id=?1 AND user_id=?2",
        (id, &u.id, st),
    )? == 0
    {
        return Err(gone("job"));
    }
    Ok(Json(json!({ "ok": true })))
}
pub async fn import(State(app): State<S>, u: User, body: axum::body::Bytes) -> R<Json<Value>> {
    let v: Value =
        serde_json::from_slice(&body).map_err(|_| bad("This is not JSON with a list of jobs."))?;
    let (list, skipped) = parse_import(&v, Utc::now())?;
    app.db.tx(|t| {
        if v["clearFirst"] == true { t.execute("DELETE FROM job_listings WHERE user_id=?1 AND source='import'", [&u.id])?; }
        for p in &list { t.execute("INSERT INTO job_listings(id,user_id,source,external_id,posting,created_at) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(user_id,source,external_id) DO UPDATE SET posting=excluded.posting", (new_id(), &u.id, &p.source, &p.external_id, json!(p).to_string(), now()))?; }
        Ok(())
    })?;
    Ok(Json(json!({ "imported": list.len(), "skipped": skipped })))
}
pub async fn cv(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let (name, d) = data::file_of(&b)?;
    let (f, _) = data::store_file(&app, &u.id, &name, "cv", None, d).await?;
    let id = s(&f["id"]);
    // The search compares words, so a photographed CV is read at once.
    let read = crate::reader::stored(&app, &u.id, &id, None, &mut |_| {}).await;
    let some = |r: crate::reader::Stored| {
        let (text, unread) = (r.text, r.unread);
        crate::docs::Doc {
            text,
            unread,
            ..Default::default()
        }
        .only_text()
    };
    if let Err(e) = read.and_then(some) {
        app.db
            .exec("DELETE FROM files WHERE id=?1 AND user_id=?2", (&id, &u.id))?;
        return Err(e);
    }
    ensure(&app, &u.id)?;
    if let Some(old) = load(&app, &u.id)?.cv {
        app.db.exec(
            "DELETE FROM files WHERE id=?1 AND user_id=?2 AND kind='cv'",
            (old, &u.id),
        )?;
    }
    app.db.exec(
        "UPDATE job_state SET cv_file=?2 WHERE user_id=?1",
        (&u.id, s(&f["id"])),
    )?;
    Ok(Json(json!({ "cv": { "id": f["id"], "name": f["name"] } })))
}
pub async fn key_put(State(app): State<S>, u: User, b: Body) -> R<Json<Value>> {
    let k = b.str("key").trim().to_string();
    if k.is_empty() || k.len() > 200 || k.contains(char::is_whitespace) {
        return Err(bad("That does not look like a key."));
    }
    ensure(&app, &u.id)?;
    app.db.exec(
        "UPDATE job_state SET key_box=?2 WHERE user_id=?1",
        (&u.id, app.seal.seal(&k)?),
    )?;
    Ok(Json(json!({ "ok": true })))
}
pub async fn key_delete(State(app): State<S>, u: User) -> R<Json<Value>> {
    app.db.exec(
        "UPDATE job_state SET key_box=NULL WHERE user_id=?1",
        [&u.id],
    )?;
    Ok(Json(json!({ "ok": true })))
}

fn md(t: &str) -> String {
    t.chars()
        .flat_map(|c| {
            if "\\`*_[]<>#|!".contains(c) {
                vec!['\\', c]
            } else {
                vec![c]
            }
        })
        .collect()
}
fn pounds(n: i64) -> String {
    let t = n.to_string();
    let mut o = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i).is_multiple_of(3) {
            o.push(',');
        }
        o.push(c);
    }
    format!("£{o}")
}
fn pay(p: &Posting) -> String {
    let span = |lo: i64, hi: i64, per: &str| {
        if lo > 0 && hi > lo {
            format!("{} to {} {per}", pounds(lo), pounds(hi))
        } else if lo.max(hi) > 0 {
            format!("{} {per}", pounds(lo.max(hi)))
        } else {
            String::new()
        }
    };
    let y = span(p.salary_min, p.salary_max, "a year");
    if y.is_empty() {
        span(p.day_rate_min, p.day_rate_max, "a day")
    } else {
        y
    }
}
/// The run as Markdown. Text of a posting cannot add links or headings to it.
pub fn write_report(r: &Value, list: &[Value]) -> String {
    let mut o = format!("# Job search, {}\n\n## Sources\n\n", s(&r["started_at"]));
    for x in r["sources"].as_array().into_iter().flatten() {
        o.push_str(&format!(
            "- **{}**: {}, {} found{}\n",
            if x["source"] == "reed" {
                "Reed"
            } else {
                "Imported jobs"
            },
            s(&x["status"]),
            x["found"],
            x["note"]
                .as_str()
                .map_or(String::new(), |n| format!(". {}", md(n)))
        ));
    }
    o.push_str(&format!(
        "\n## {} fit, {} recommended\n",
        list.len(),
        r["recommended"]
    ));
    for x in list {
        let p: Posting = serde_json::from_value(x["posting"].clone()).unwrap_or_default();
        let t = if p.url.is_empty() {
            md(&p.title)
        } else {
            format!(
                "[{}](<{}>)",
                md(&p.title),
                p.url
                    .replace('<', "%3C")
                    .replace('>', "%3E")
                    .replace(' ', "%20")
            )
        };
        o.push_str(&format!(
            "\n### {t}, {}\n\n**{} of 100**{}\n\n",
            md(&p.company),
            x["score"],
            if x["recommended"] == true {
                ", recommended"
            } else {
                ""
            }
        ));
        let facts: Vec<String> = [
            p.location.clone(),
            pay(&p),
            p.work_mode.clone(),
            p.employment_type.clone(),
        ]
        .into_iter()
        .filter(|f| !f.is_empty())
        .collect();
        let join = |k: &str| {
            x[k].as_array()
                .into_iter()
                .flatten()
                .map(s)
                .collect::<Vec<_>>()
                .join("; ")
        };
        for (head, t) in [
            ("", facts.join(", ")),
            ("For it: ", join("reasons")),
            ("To check: ", join("risks")),
        ] {
            if !t.is_empty() {
                o.push_str(&format!("- {head}{}\n", md(&t)));
            }
        }
    }
    if let Some(x) = r["rejected"].as_object().filter(|x| !x.is_empty()) {
        o.push_str("\n## Left out\n\n");
        for (k, n) in x {
            o.push_str(&format!("- {k}: {n}\n"));
        }
    }
    o
}
pub async fn report(State(app): State<S>, u: User, Path(id): Path<String>) -> R<Response> {
    let (r, l) = one(&app, &u.id, &id)?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/markdown; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"job-search.md\"",
            ),
        ],
        write_report(&r, &l),
    )
        .into_response())
}
/// Looks once a minute whether a planned search is due.
pub async fn clock(app: S) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        for r in app
            .db
            .rows("SELECT user_id FROM job_state", [])
            .unwrap_or_default()
        {
            let user = s(&r["user_id"]);
            let Ok(st) = load(&app, &user) else { continue };
            let Some(day) = st
                .schedule
                .due(Utc::now())
                .filter(|d| st.last_day.as_ref() != Some(d))
            else {
                continue;
            };
            let _ = app.db.exec(
                "UPDATE job_state SET last_day=?2 WHERE user_id=?1",
                (&user, &day),
            ); // first, so that a crash cannot repeat it for ever
            if let Err(e) = search_now(&app, &user, Some(&day)).await {
                tracing::warn!(event = "planned_search_failed", detail = %e.msg, "jobs");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(t: &str) -> DateTime<Utc> {
        t.parse().unwrap()
    }
    #[test]
    fn whole_words() {
        assert!(has("go and rust", "go"));
        assert!(!has("google", "go"));
        assert!(!has("c++ dev", "c"));
        assert!(has("c++ dev", "c++"));
        assert!(has("uses .net.", ".net"));
    }
    #[test]
    fn scores_can_be_followed() {
        let q = Search {
            titles: vec!["Rust Engineer".into()],
            skills: vec!["Rust".into(), "SQL".into()],
            min_salary: 50_000,
            ..Default::default()
        };
        let p = Posting {
            title: "Senior Engineer (Rust)".into(),
            company: "A".into(),
            description: "Rust and SQL".into(),
            salary_max: 70_000,
            ..Default::default()
        };
        assert_eq!(q.reject(&p, Utc::now()), None);
        let m = q.score(&p, &HashSet::new());
        assert_eq!((m.score, m.recommended), (100, true));
        assert_eq!(
            q.reject(
                &Posting {
                    salary_max: 40_000,
                    ..p.clone()
                },
                Utc::now()
            ),
            Some("salary too low")
        );
        assert_eq!(
            q.reject(
                &Posting {
                    posted: Some(Utc::now() - Duration::days(30)),
                    ..p
                },
                Utc::now()
            ),
            Some("too old")
        );
    }
    #[test]
    fn imports_are_cleaned() {
        let (l, skipped) = parse_import(&json!({ "jobs": [{ "jobTitle": "<b>Dev</b>", "companyName": "X &amp; Y", "url": "javascript:alert(1)", "description": "Hybrid role" }, { "title": "no company" }, { "jobTitle": "Dev", "companyName": "X & Y" }] }), Utc::now()).unwrap();
        assert_eq!((l.len(), skipped), (1, 2));
        assert_eq!(
            (
                l[0].title.as_str(),
                l[0].company.as_str(),
                l[0].url.as_str(),
                l[0].work_mode.as_str()
            ),
            ("Dev", "X & Y", "", "hybrid")
        );
    }
    #[test]
    fn the_clock_change_is_handled() {
        let z = Schedule {
            enabled: true,
            time: "01:30".into(),
            time_zone: "Europe/London".into(),
        };
        assert_eq!(
            z.next(at("2027-03-27T12:00:00Z")).unwrap(),
            at("2027-03-28T01:00:00Z")
        ); // 01:30 does not exist that day
        assert_eq!(
            z.next(at("2026-12-01T00:00:00Z")).unwrap(),
            at("2026-12-01T01:30:00Z")
        );
        assert_eq!(
            z.due(at("2026-12-01T02:00:00Z")).as_deref(),
            Some("2026-12-01")
        );
        assert_eq!(z.due(at("2026-12-01T20:00:00Z")), None);
    }
    #[test]
    fn a_report_has_no_links_of_strangers() {
        let r = write_report(
            &json!({ "started_at": "now", "sources": [], "recommended": 0 }),
            &[json!({ "score": 1, "posting": { "title": "[x](http://bad)", "company": "# C" } })],
        );
        assert!(r.contains(r"\[x\](http://bad)") && r.contains(r"\# C"));
    }
}
