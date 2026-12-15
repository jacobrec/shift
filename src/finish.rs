use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Ratings {
    pub deaths: usize,
    pub time: usize,
    pub carrots: usize,
    pub overall: usize,
}

pub fn rate(deaths: u32, seconds: f32, carrots: u32, total_carrots: u32) -> Ratings {
    const MINUTE: f32 = 60.0;
    let deaths = [1000, 500, 100, 50, 25].iter().filter(|&&t| deaths <= t).count();
    let time = [180.0 * MINUTE, 120.0 * MINUTE, 60.0 * MINUTE, 45.0 * MINUTE, 30.0 * MINUTE].iter().filter(|&&t| seconds <= t).count();
    let n = total_carrots;
    let carrots = [n.div_ceil(4), n.div_ceil(2), (3 * n).div_ceil(4), (7 * n).div_ceil(8), n].iter().filter(|&&t| carrots >= t).count();
    let overall = if deaths + time + carrots == 15 { 5 } else { (((deaths + time + carrots) as f32 / 3.0).round() as usize).min(4) };
    Ratings { deaths, time, carrots, overall }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct RunRecord {
    pub date: chrono::DateTime<chrono::Utc>,
    pub deaths: u32,
    pub seconds: f32,
    pub carrots: u32,
    pub total_carrots: u32,
    pub assist_used: bool,
    pub season_changes: u32,
    pub jumps: u32,
    pub ratings: Ratings,
}

pub fn format_time(seconds: f32) -> String {
    let seconds = seconds as u32;
    format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}
