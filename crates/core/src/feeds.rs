//! Parsers for the few things that come from the network, and for Steam's own files.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

/// Open-Meteo's geocoding answer: every town of that name, so the user can pick.
pub fn towns(json: &str) -> Vec<Town> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let region = [s(t, "admin1"), s(t, "country")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            Some(Town { name: s(t, "name"), region, lat: t["latitude"].as_f64()?, lon: t["longitude"].as_f64()? })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

pub fn sky(code: i64) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 => Sky::Partly,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95.. => Sky::Storm,
        _ => Sky::Cloudy,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub temp: f32,
    pub feels: f32,
    pub wind: f32,
    pub humidity: f32,
    pub sky: Sky,
    pub day: bool,
    /// Local hour, temperature, sky, chance of rain.
    pub hours: Vec<(u8, f32, Sky, f32)>,
    /// Date, low, high, sky.
    pub days: Vec<(Date, f32, f32, Sky)>,
}

pub fn weather(json: &str) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let c = v.get("current")?;
    let f = |x: &Value| x.as_f64().unwrap_or(0.0) as f32;
    let now = c["time"].as_str()?;
    let h = &v["hourly"];
    let hours = h["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter(|(_, t)| t.as_str().is_some_and(|t| t >= now.get(..13).unwrap_or(now)))
        .take(24)
        .filter_map(|(i, t)| Some((t.as_str()?.get(11..13)?.parse().ok()?, f(&h["temperature_2m"][i]), sky(h["weather_code"][i].as_i64()?), f(&h["precipitation_probability"][i]))))
        .collect();
    let d = &v["daily"];
    let days = d["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, t)| Some((Date::parse(t.as_str()?)?, f(&d["temperature_2m_min"][i]), f(&d["temperature_2m_max"][i]), sky(d["weather_code"][i].as_i64()?))))
        .collect();
    Some(Weather {
        temp: f(&c["temperature_2m"]),
        feels: f(&c["apparent_temperature"]),
        wind: f(&c["wind_speed_10m"]),
        humidity: f(&c["relative_humidity_2m"]),
        sky: sky(c["weather_code"].as_i64()?),
        day: c["is_day"].as_i64() != Some(0),
        hours,
        days,
    })
}

/// The public contributions calendar of a GitHub profile: `(date, level 0-4, count)`, oldest first.
pub fn contributions(html: &str) -> Vec<(Date, u8, u32)> {
    let attr = |tag: &str, k: &str| -> Option<String> {
        let s = tag.find(&format!("{k}=\""))? + k.len() + 2;
        Some(tag[s..].split('"').next()?.to_string())
    };
    let mut counts = std::collections::HashMap::new();
    for t in html.split("<tool-tip").skip(1) {
        let (Some(id), Some(text)) = (attr(t.split('>').next().unwrap_or(""), "for"), t.split('>').nth(1)) else { continue };
        let n = text.trim_start().split(' ').next().unwrap_or("").replace(',', "").parse::<u32>().unwrap_or(0);
        counts.insert(id, n);
    }
    let mut out: Vec<_> = html
        .split("<td")
        .skip(1)
        .filter_map(|t| {
            let tag = t.split('>').next()?;
            let date = Date::parse(&attr(tag, "data-date")?)?;
            let n = attr(tag, "id").and_then(|id| counts.get(&id).copied()).unwrap_or(0);
            Some((date, attr(tag, "data-level")?.parse().ok()?, n))
        })
        .collect();
    out.sort();
    out
}

/// A Nouns DAO governance proposal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    pub id: String,
    pub title: String,
    pub proposer: String,
    pub proposer_ens: Option<String>,
    pub status: String,
    pub for_votes: u64,
    pub against_votes: u64,
    pub abstain_votes: u64,
}

impl Proposal {
    /// Shortened `0x1234…abcd` address for compact display.
    pub fn short_proposer(&self) -> String {
        let s = self.proposer.trim();
        if s.len() > 12 && s.is_ascii() {
            format!("{}…{}", &s[..6], &s[s.len() - 4..])
        } else {
            s.to_string()
        }
    }

    /// ENS name when resolved, otherwise the shortened address.
    pub fn proposer_display(&self) -> String {
        self.proposer_ens.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| self.short_proposer())
    }

    pub fn url(&self) -> String {
        format!("https://nouns.wtf/vote/{}", self.id)
    }
}

/// Parses an ENS reverse-resolution JSON response (e.g. `api.ensideas.com/ens/resolve/<address>`).
pub fn ens_name(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    let name = v.get("name").and_then(Value::as_str)?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Parses the GraphQL response for Nouns DAO proposals from the public subgraph.
pub fn nouns_proposals(json: &str) -> Vec<Proposal> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let num = |x: &Value| x.as_u64().or_else(|| x.as_str()?.parse().ok()).unwrap_or(0);
    v["data"]["proposals"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let id = p.get("id").and_then(Value::as_str)?.trim().to_string();
            if id.is_empty() {
                return None;
            }
            let title = p.get("title").and_then(Value::as_str).unwrap_or("").trim().to_string();
            let proposer = p.get("proposer").and_then(|pr| pr.get("id").and_then(Value::as_str).or_else(|| pr.as_str())).unwrap_or("").trim().to_string();
            let status = p.get("status").and_then(Value::as_str).unwrap_or("").trim().to_string();
            Some(Proposal { id, title, proposer, proposer_ens: None, status, for_votes: num(&p["forVotes"]), against_votes: num(&p["againstVotes"]), abstain_votes: num(&p["abstainVotes"]) })
        })
        .collect()
}

/// `"key" "value"` pairs anywhere in a Valve KeyValues file.
pub fn vdf<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    text.lines()
        .filter_map(|l| {
            let mut q = l.split('"');
            q.next()?;
            let k = q.next()?;
            q.next()?;
            let v = q.next()?;
            k.eq_ignore_ascii_case(key).then_some(v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_a_london() {
        let t = towns(
            r#"{"results":[{"name":"London","admin1":"England","country":"United Kingdom","latitude":51.5,"longitude":-0.1},{"name":"London","admin1":"Ontario","country":"Canada","latitude":42.9,"longitude":-81.2}]}"#,
        );
        assert_eq!(t[1].region, "Ontario, Canada");
        assert!(towns("{}").is_empty() && towns("x").is_empty());
    }
    #[test]
    fn reads_weather() {
        let w = weather(
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":5.1,"apparent_temperature":2.0,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1},
          "hourly":{"time":["2026-12-24T10:00","2026-12-24T11:00","2026-12-24T12:00"],"temperature_2m":[4,5,6],"weather_code":[3,61,0],"precipitation_probability":[1,2,3]},
          "daily":{"time":["2026-12-24"],"temperature_2m_min":[1],"temperature_2m_max":[7],"weather_code":[95]}}"#,
        )
        .unwrap();
        assert_eq!((w.sky, w.hours.len(), w.hours[0].0, w.days[0].3), (Sky::Rain, 2, 11, Sky::Storm));
        assert!(weather("{}").is_none());
    }
    #[test]
    fn reads_contributions() {
        let h = r#"<td data-date="2026-12-24" id="d-0-1" data-level="3" role="x"></td><td data-date="2026-12-23" id="d-0-0" data-level="0"></td>
          <tool-tip id="t1" for="d-0-1" x>13 contributions on December 24th.</tool-tip><tool-tip for="d-0-0">No contributions on December 23rd.</tool-tip>"#;
        assert_eq!(contributions(h), [(Date::new(2026, 12, 23), 0, 0), (Date::new(2026, 12, 24), 3, 13)]);
    }
    #[test]
    fn reads_steam() {
        assert_eq!(vdf("\"AppState\"\n{\n\t\"appid\"\t\t\"322170\"\n\t\"name\"\t\t\"Geometry Dash\"\n}", "name"), ["Geometry Dash"]);
    }
    #[test]
    fn reads_nouns_proposals() {
        let j = r#"{"data":{"proposals":[
            {"id":"1004","title":"Return the leftover Prop 331 ETH from Optimism","status":"PENDING","proposer":{"id":"0x6418d84081766bdae7459cc2675a4e615e7d3035"},"forVotes":"12","againstVotes":"3","abstainVotes":"1"},
            {"id":"1003","title":"Three-Dimensional Products Library","status":"ACTIVE","proposer":"0xedc1a397589a0236c4810883b7d559288a5fe7e1","forVotes":65,"againstVotes":16,"abstainVotes":0}
        ]}}"#;
        let mut ps = nouns_proposals(j);
        assert_eq!(ps.len(), 2);
        assert_eq!(ps[0].id, "1004");
        assert_eq!(ps[0].title, "Return the leftover Prop 331 ETH from Optimism");
        assert_eq!(ps[0].short_proposer(), "0x6418…3035");
        assert_eq!(ps[0].proposer_display(), "0x6418…3035");
        ps[0].proposer_ens = ens_name(r#"{"address":"0x6418D84081766bdaE7459Cc2675A4E615E7d3035","name":"nounsbot.eth"}"#);
        assert_eq!(ps[0].proposer_display(), "nounsbot.eth");
        assert_eq!(ps[0].url(), "https://nouns.wtf/vote/1004");
        assert_eq!((ps[0].for_votes, ps[0].against_votes, ps[0].abstain_votes), (12, 3, 1));
        assert_eq!(ps[1].proposer, "0xedc1a397589a0236c4810883b7d559288a5fe7e1");
        assert_eq!(ens_name(r#"{"name":null}"#), None);
        assert_eq!(ens_name(r#"{"name":""}"#), None);
        assert_eq!(ens_name("not json"), None);
        assert!(nouns_proposals("{}").is_empty() && nouns_proposals("bad").is_empty());
    }
}
