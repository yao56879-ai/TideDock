//! Open-Meteo, queried on a worker thread. No location or account APIs.
use crate::store::wide;
use anyhow::{Result, ensure};
use chrono::{Local, TimeZone};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver},
};
use windows_sys::Win32::Networking::WinHttp::*;

pub fn worker<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
) -> Receiver<Result<T>> {
    let (send, recv) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(job());
    });
    recv
}
struct Internet(*mut c_void);
impl Internet {
    fn new(ptr: *mut c_void) -> Result<Self> {
        if ptr.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(Self(ptr))
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn get<T: DeserializeOwned>(host: &str, path: &str) -> Result<T> {
    fn ok(value: i32) -> Result<()> {
        if value == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(())
    }
    let mut bytes = Vec::new();
    unsafe {
        let session = Internet::new(WinHttpOpen(
            wide("TideDock/4.0").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        ok(WinHttpSetTimeouts(session.0, 6000, 6000, 6000, 13000))?;
        let conn = Internet::new(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let req = Internet::new(WinHttpOpenRequest(
            conn.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        ok(WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            4,
        ))?;
        ok(WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0))?;
        ok(WinHttpReceiveResponse(req.0, null_mut()))?;
        let mut status = 0u32;
        ok(WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut 4,
            null_mut(),
        ))?;
        ensure!(status == 200, "Open-Meteo HTTP {status}");
        let mut buf = [0u8; 8192];
        loop {
            let mut n = 0;
            ok(WinHttpReadData(
                req.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut n,
            ))?;
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n as usize]);
            ensure!(bytes.len() < 1024 * 1024, "天气响应过大");
        }
    }
    Ok(serde_json::from_slice(&bytes)?)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct City {
    pub name: String,
    #[serde(default)]
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}
impl City {
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && (-90.0..=90.0).contains(&self.lat)
            && (-180.0..=180.0).contains(&self.lon)
    }
    pub fn key(&self) -> String {
        format!("{:.2},{:.2}", self.lat, self.lon)
    }
    pub fn title(&self) -> String {
        if self.region.is_empty() {
            self.name.clone()
        } else {
            format!("{}  ·  {}", self.name, self.region)
        }
    }
}
pub fn common() -> Vec<City> {
    [
        ("杭州", "浙江", 30.29, 120.16),
        ("宁波", "浙江", 29.88, 121.55),
        ("上海", "上海", 31.23, 121.47),
        ("北京", "北京", 39.91, 116.40),
        ("深圳", "广东", 22.55, 114.07),
        ("广州", "广东", 23.12, 113.25),
    ]
    .into_iter()
    .map(|(name, region, lat, lon)| City {
        name: name.into(),
        region: region.into(),
        lat,
        lon,
    })
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Mist,
    Rain,
    Snow,
}
impl Sky {
    pub const ALL: [Self; 4] = [Self::Clear, Self::Mist, Self::Rain, Self::Snow];
    pub fn prefix(self) -> &'static str {
        ["", "Mist", "Rain", "Snow"][self as usize]
    }
    pub fn label(self) -> &'static str {
        ["晴朗", "阴雾", "雨天", "雪天"][self as usize]
    }
    fn from_code(code: u8) -> Option<Self> {
        match code {
            0..=2 => Some(Self::Clear),
            3 | 45 | 48 => Some(Self::Mist),
            71 | 73 | 75 | 77 | 85 | 86 => Some(Self::Snow),
            51 | 53 | 55 | 56 | 57 | 61 | 63 | 65 | 66 | 67 | 80..=82 | 95..=97 | 99 => {
                Some(Self::Rain)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Report {
    pub time: i64,
    pub weather_code: Option<u8>,
}
impl Report {
    pub fn sky(&self, now: i64) -> Option<Sky> {
        if self.time > now + 900 || self.time <= now - 7200 {
            return None;
        }
        Sky::from_code(self.weather_code?)
    }
    pub fn label(&self) -> String {
        let name = match self.weather_code.unwrap_or(0) {
            0 => "晴",
            1 | 2 => "少云",
            3 => "阴",
            45 | 48 => "雾",
            71..=77 | 85 | 86 => "降雪",
            95.. => "雷雨",
            _ => "降雨",
        };
        let time = Local
            .timestamp_opt(self.time, 0)
            .single()
            .map(|t| t.format("%H:%M").to_string())
            .unwrap_or_default();
        format!("{name}  {time}")
    }
}
pub fn current(city: City) -> Result<Report> {
    #[derive(Deserialize)]
    struct Response {
        current: Report,
    }
    ensure!(city.valid(), "无效城市");
    let path = format!(
        "/v1/forecast?latitude={:.2}&longitude={:.2}&current=weather_code&timeformat=unixtime",
        city.lat, city.lon
    );
    let report = get::<Response>("api.open-meteo.com", &path)?.current;
    ensure!(
        report.sky(Local::now().timestamp()).is_some(),
        "天气数据已过期或无法识别"
    );
    Ok(report)
}

#[derive(Deserialize)]
struct Places {
    #[serde(default)]
    results: Vec<Place>,
}
#[derive(Deserialize)]
struct Place {
    name: String,
    latitude: f64,
    longitude: f64,
    admin1: Option<String>,
    admin2: Option<String>,
    country_code: Option<String>,
    population: Option<u64>,
    feature_code: Option<String>,
}
pub fn search(query: &str) -> Result<Vec<City>> {
    let mut name = query.trim().to_owned();
    if name.chars().count() > 2 && name.ends_with(['市', '区', '县']) {
        name.pop();
    }
    if let Some(c) = common().into_iter().find(|c| c.name == name) {
        return Ok(vec![c]);
    }
    if name.is_empty() {
        return Ok(Vec::new());
    }
    let escaped: String = name
        .as_bytes()
        .iter()
        .map(|b| format!("%{b:02X}"))
        .collect();
    let path = format!("/v1/search?name={escaped}&count=20&language=zh&format=json");
    let mut cities = get::<Places>("geocoding-api.open-meteo.com", &path)?.results;
    cities.sort_by_key(|p| {
        std::cmp::Reverse((
            p.country_code.as_deref() == Some("CN"),
            p.name == name,
            p.population,
            p.feature_code.as_deref() == Some("PPLA"),
        ))
    });
    let mut found = Vec::<City>::new();
    for p in cities {
        let mut region = Vec::new();
        for part in [p.country_code.filter(|c| c != "CN"), p.admin1, p.admin2]
            .into_iter()
            .flatten()
        {
            if !part.is_empty() && part != p.name && !region.contains(&part) {
                region.push(part)
            }
        }
        let c = City {
            name: p.name,
            region: region.join(" · "),
            lat: (p.latitude * 100.).round() / 100.,
            lon: (p.longitude * 100.).round() / 100.,
        };
        if c.valid() && !found.iter().any(|prev| prev.key() == c.key()) {
            found.push(c)
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn city_and_freshness() {
        assert_eq!(search("杭州市").unwrap()[0], common()[0]);
        let r = Report {
            time: 10000,
            weather_code: Some(48),
        };
        assert_eq!(r.sky(9100), Some(Sky::Mist));
        assert_eq!(r.sky(9099), None);
        assert_eq!(r.sky(17199), Some(Sky::Mist));
        assert_eq!(r.sky(17200), None);
        assert_eq!(Sky::from_code(74), None);
    }
    #[test]
    #[ignore = "requires an active network connection"]
    fn live_service() -> Result<()> {
        let r = current(common().remove(0))?;
        println!("杭州天气 {}", r.label());
        let list = search("绍兴市")?;
        assert!(list.iter().any(|c| c.name.contains("绍兴")));
        println!("城市查询返回 {} 项", list.len());
        Ok(())
    }
}
