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

/// A player currently connected to the iMe Roleplay FiveM server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImePlayer {
    pub id: u32,
    pub name: String,
    pub ping: u32,
}

/// Live snapshot of a FiveM server from Cfx.re.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImeServer {
    pub hostname: String,
    pub clients: u32,
    pub max_clients: u32,
    pub players: Vec<ImePlayer>,
    pub lssd: u32,
    pub lspd: u32,
    pub sasp: u32,
    pub medic: u32,
    pub gov: u32,
}

/// Checks for a short tag (e.g. `ems`, `gov`) bounded by non-alphanumeric separators or FiveM `x` joiners,
/// avoiding accidental substring matches inside ordinary words like `items` or `governor`.
fn has_bounded_tag(low: &str, tag: &str) -> bool {
    let bytes = low.as_bytes();
    let sep = |b: u8| !b.is_ascii_alphanumeric() || b == b'x';
    let mut from = 0;
    while let Some(pos) = low[from..].find(tag) {
        let start = from + pos;
        let end = start + tag.len();
        let left_ok = start == 0 || sep(bytes[start - 1]);
        let right_ok = end == bytes.len() || sep(bytes[end]);
        if left_ok && right_ok {
            return true;
        }
        from = start + 1;
    }
    false
}

/// Whether a FiveM player name belongs to a known agency tag (`LSSD`, `LSPD`, `SASP`, `MEDIC`, `GOV`).
pub fn matches_ime_tag(name: &str, tag: &str) -> bool {
    let low = name.to_ascii_lowercase();
    match tag.trim().to_ascii_lowercase().as_str() {
        "" => false,
        "medic" | "ems" => low.contains("medic") || has_bounded_tag(&low, "ems"),
        "gov" => has_bounded_tag(&low, "gov"),
        other => low.contains(other),
    }
}

impl ImeServer {
    /// Players matching `tag` (`LSSD`, `LSPD`, `SASP`, `MEDIC`, `GOV`, or custom substring).
    pub fn tagged(&self, tag: &str) -> Vec<&ImePlayer> {
        self.players.iter().filter(|p| matches_ime_tag(&p.name, tag)).collect()
    }
    /// Unique players carrying any of the LSSD, LSPD, or SASP tags.
    pub fn leo_total(&self) -> u32 {
        self.players
            .iter()
            .filter(|p| matches_ime_tag(&p.name, "lssd") || matches_ime_tag(&p.name, "lspd") || matches_ime_tag(&p.name, "sasp"))
            .count() as u32
    }
    /// Online players matching a tracked query (case-insensitive substring).
    pub fn match_tracked(&self, query: &str) -> Vec<&ImePlayer> {
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return vec![];
        }
        self.players.iter().filter(|p| p.name.to_ascii_lowercase().contains(&needle)).collect()
    }
    /// Deduplicated online players matching any tracked entry, in tracked list order.
    pub fn online_tracked(&self, tracked: &[String]) -> Vec<&ImePlayer> {
        let mut seen = std::collections::HashSet::new();
        let mut out = vec![];
        for q in tracked {
            for p in self.match_tracked(q) {
                if seen.insert(p.id) {
                    out.push(p);
                }
            }
        }
        out
    }
    /// Online player suggestions matching `query` that are not already in `tracked`.
    pub fn suggest_players(&self, query: &str, tracked: &[String], limit: usize) -> Vec<&ImePlayer> {
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() || limit == 0 {
            return vec![];
        }
        let mut matches: Vec<_> = self
            .players
            .iter()
            .filter(|p| {
                let low = p.name.to_ascii_lowercase();
                low.contains(&needle) && !tracked.iter().any(|t| t.trim().eq_ignore_ascii_case(&p.name))
            })
            .collect();
        matches.sort_by(|a, b| {
            let (al, bl) = (a.name.to_ascii_lowercase(), b.name.to_ascii_lowercase());
            bl.starts_with(&needle).cmp(&al.starts_with(&needle)).then_with(|| al.cmp(&bl))
        });
        matches.truncate(limit);
        matches
    }
}

/// Returns `(joined, left)` tracked players between two consecutive server snapshots.
pub fn ime_tracked_diff<'a>(before: &'a ImeServer, after: &'a ImeServer, tracked: &[String]) -> (Vec<&'a ImePlayer>, Vec<&'a ImePlayer>) {
    let prev = before.online_tracked(tracked);
    let next = after.online_tracked(tracked);
    let same = |a: &ImePlayer, b: &ImePlayer| a.id == b.id || a.name.eq_ignore_ascii_case(&b.name);
    let joined = next.iter().copied().filter(|p| !prev.iter().any(|o| same(o, p))).collect();
    let left = prev.iter().copied().filter(|p| !next.iter().any(|n| same(n, p))).collect();
    (joined, left)
}

/// Removes FiveM `^0`–`^9` and formatting color codes from a server hostname.
fn strip_fivem_colors(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '^' && chars.peek().is_some_and(|n| matches!(n, '0'..='9' | '*' | '_' | '~' | '=' | 'r' | 'R')) {
            chars.next();
            continue;
        }
        out.push(c);
    }
    out
}

/// Parses a Cfx.re `/api/servers/single/<id>` response.
pub fn ime_server(json: &str) -> Option<ImeServer> {
    let v: Value = serde_json::from_str(json).ok()?;
    let d = v.get("Data")?.as_object()?;
    let hostname = d.get("hostname").and_then(Value::as_str).map(strip_fivem_colors).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "iMe Roleplay".into());
    let mut players: Vec<ImePlayer> = d
        .get("players")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let name = p.get("name").and_then(Value::as_str)?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            let id = p.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
            let ping = p.get("ping").and_then(Value::as_u64).unwrap_or(0) as u32;
            Some(ImePlayer { id, name, ping })
        })
        .collect();
    players.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    let (mut lssd, mut lspd, mut sasp, mut medic, mut gov) = (0u32, 0u32, 0u32, 0u32, 0u32);
    for p in &players {
        if matches_ime_tag(&p.name, "lssd") {
            lssd += 1;
        }
        if matches_ime_tag(&p.name, "lspd") {
            lspd += 1;
        }
        if matches_ime_tag(&p.name, "sasp") {
            sasp += 1;
        }
        if matches_ime_tag(&p.name, "medic") {
            medic += 1;
        }
        if matches_ime_tag(&p.name, "gov") {
            gov += 1;
        }
    }
    let clients = d.get("clients").and_then(Value::as_u64).map(|n| n as u32).unwrap_or(players.len() as u32);
    let max_clients = d.get("sv_maxclients").or_else(|| d.get("svMaxclients")).and_then(Value::as_u64).unwrap_or(0) as u32;
    Some(ImeServer { hostname, clients, max_clients, players, lssd, lspd, sasp, medic, gov })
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
    fn reads_ime_server_and_matches_tags_and_tracked() {
        let j = r#"{"EndPoint":"xlak6de","Data":{
            "hostname":"^1iMe ^7Roleplay",
            "clients":9,
            "sv_maxclients":2048,
            "players":[
                {"id":86,"name":"LSSDx4BarevsKi","ping":24},
                {"id":85,"name":"[LSPD] ucup-meletup.site","ping":31},
                {"id":12,"name":"SASP - Officer Kai","ping":18},
                {"id":1,"name":"IMExE-MEDIC EL #EMS #IMESTRONG","ping":9},
                {"id":2,"name":"MEDIC - KIMIKO","ping":15},
                {"id":7,"name":"GOV - VAYNARD SINCLAIR","ping":20},
                {"id":3,"name":"Jevrin","ping":28},
                {"id":4,"name":"GemsAndItems","ping":22},
                {"id":34,"name":"Governor","ping":27}
            ]
        }}"#;
        let s = ime_server(j).unwrap();
        assert_eq!(s.hostname, "iMe Roleplay");
        assert_eq!((s.clients, s.max_clients, s.players.len()), (9, 2048, 9));
        // GemsAndItems must not match EMS; Governor must not match GOV.
        assert_eq!((s.lssd, s.lspd, s.sasp, s.medic, s.gov, s.leo_total()), (1, 1, 1, 2, 1, 3));
        assert_eq!(s.tagged("LSSD").len(), 1);
        assert_eq!(s.tagged("LSPD")[0].name, "[LSPD] ucup-meletup.site");
        assert_eq!(s.tagged("MEDIC").len(), 2);
        assert_eq!(s.tagged("GOV")[0].name, "GOV - VAYNARD SINCLAIR");

        let tracked = vec!["ucup".into(), "Jevrin".into(), "OfflineGuy".into(), "lspd".into()];
        let online = s.online_tracked(&tracked);
        // "lspd" also matches ucup, which is deduplicated by player id.
        assert_eq!(online.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["[LSPD] ucup-meletup.site", "Jevrin"]);

        // Tracked join/leave diff.
        let mut after = s.clone();
        after.players.retain(|p| p.id != 3);
        after.players.push(ImePlayer { id: 99, name: "OfflineGuy".into(), ping: 15 });
        let (joined, left) = ime_tracked_diff(&s, &after, &tracked);
        assert_eq!(joined.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["OfflineGuy"]);
        assert_eq!(left.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Jevrin"]);

        let suggestions = s.suggest_players("je", &["Jevrin".into()], 5);
        assert!(suggestions.is_empty());
        let suggestions = s.suggest_players("kimiko", &[], 5);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].name, "MEDIC - KIMIKO");

        assert!(ime_server("{}").is_none());
        assert!(ime_server("not json").is_none());
    }
}
