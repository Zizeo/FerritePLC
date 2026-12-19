use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use ferrite_core::IecValue;
use ferrite_runtime::PlcRuntime;

use crate::theme::StudioTheme;

const MAX_POINTS_PER_CHANNEL: usize = 2000;

#[derive(Debug, Clone)]
pub struct TrendChannel {
    pub name: String,
    pub color: Color,
    pub enabled: bool,
    pub points: VecDeque<[f64; 2]>,
}

impl TrendChannel {
    pub fn new(name: String, color: Color) -> Self {
        Self {
            name,
            color,
            enabled: true,
            points: VecDeque::with_capacity(MAX_POINTS_PER_CHANNEL),
        }
    }

    pub fn push(&mut self, time_s: f64, val: f64, max_age_s: f64) {
        self.points.push_back([time_s, val]);
        while let Some(&[t, _]) = self.points.front() {
            if time_s - t > max_age_s || self.points.len() > MAX_POINTS_PER_CHANNEL {
                self.points.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }
}

pub struct TrendPlotter {
    pub start_time: Instant,
    pub paused: bool,
    pub paused_at_s: Option<f64>,
    pause_started: Option<Instant>,
    pub time_window_s: f64,
    pub channels: HashMap<String, TrendChannel>,
    pub new_channel_tag: String,
}

impl Default for TrendPlotter {
    fn default() -> Self {
        let mut channels = HashMap::new();
        channels.insert(
            "SP".to_string(),
            TrendChannel::new(
                "SP (Setpoint)".to_string(),
                Color::from_rgb(1.0, 0.843, 0.0),
            ),
        );
        channels.insert(
            "PV".to_string(),
            TrendChannel::new(
                "PV (Process Var)".to_string(),
                Color::from_rgb(0.282, 0.792, 0.894),
            ),
        );
        channels.insert(
            "OUT".to_string(),
            TrendChannel::new(
                "OUT (Control)".to_string(),
                Color::from_rgb(0.180, 0.835, 0.451),
            ),
        );
        channels.insert(
            "ERR".to_string(),
            TrendChannel::new(
                "ERR (Error)".to_string(),
                Color::from_rgb(1.0, 0.420, 0.420),
            ),
        );

        Self {
            start_time: Instant::now(),
            paused: false,
            paused_at_s: None,
            pause_started: None,
            time_window_s: 30.0,
            channels,
            new_channel_tag: String::new(),
        }
    }
}

impl TrendPlotter {
    /// Returns the active oscilloscope clock in seconds, frozen when paused.
    pub fn current_time_s(&self) -> f64 {
        self.paused_at_s
            .unwrap_or_else(|| self.start_time.elapsed().as_secs_f64())
    }

    /// Toggles pause while freezing the time axis and shifting `start_time` on resume
    /// so no gap appears in the waveform.
    pub fn toggle_pause(&mut self) {
        if self.paused {
            if let Some(started) = self.pause_started.take() {
                self.start_time += started.elapsed();
            }
            self.paused_at_s = None;
            self.paused = false;
        } else {
            self.paused_at_s = Some(self.start_time.elapsed().as_secs_f64());
            self.pause_started = Some(Instant::now());
            self.paused = true;
        }
    }

    /// Samples current values from live `PlcRuntime` into the trend channels.
    pub fn sample(&mut self, rt: &PlcRuntime) {
        if self.paused {
            return;
        }
        let now_s = self.current_time_s();
        let max_age = self.time_window_s * 1.5;

        // Auto-sample standard PID/corrector channels from first active corrector FB
        let first_corrector = rt.tags.fbs().iter().find(|fb| fb.kind.is_corrector());
        if let Some(fb) = first_corrector {
            if let Some(ch) = self.channels.get_mut("SP") {
                ch.push(now_s, fb.sp_real as f64, max_age);
            }
            if let Some(ch) = self.channels.get_mut("PV") {
                ch.push(now_s, fb.pv_real as f64, max_age);
            }
            if let Some(ch) = self.channels.get_mut("OUT") {
                ch.push(now_s, fb.out_real as f64, max_age);
            }
            if let Some(ch) = self.channels.get_mut("ERR") {
                ch.push(now_s, fb.err_real as f64, max_age);
            }
        }

        // Sample any custom registered symbolic tags
        for (tag_name, ch) in &mut self.channels {
            if matches!(tag_name.as_str(), "SP" | "PV" | "OUT" | "ERR") {
                continue;
            }
            if let Ok(val) = rt.read_value(tag_name) {
                let numeric_val = match val {
                    IecValue::Bool(b) => {
                        if b {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    IecValue::Sint(i) => i as f64,
                    IecValue::Int(i) => i as f64,
                    IecValue::Dint(d) => d as f64,
                    IecValue::Lint(l) => l as f64,
                    IecValue::Usint(u) => u as f64,
                    IecValue::Uint(u) => u as f64,
                    IecValue::Udint(u) => u as f64,
                    IecValue::Ulint(u) => u as f64,
                    IecValue::Byte(b) => b as f64,
                    IecValue::Word(w) => w as f64,
                    IecValue::Dword(d) => d as f64,
                    IecValue::Lword(l) => l as f64,
                    IecValue::Real(r) => r as f64,
                    IecValue::Lreal(lr) => lr,
                    IecValue::Time(ms) => ms as f64,
                    IecValue::String(_) => 0.0,
                };
                ch.push(now_s, numeric_val, max_age);
            }
        }
    }

    pub fn clear_all(&mut self) {
        let now = Instant::now();
        self.start_time = now;
        if self.paused {
            self.paused_at_s = Some(0.0);
            self.pause_started = Some(now);
        } else {
            self.paused_at_s = None;
            self.pause_started = None;
        }
        for ch in self.channels.values_mut() {
            ch.clear();
        }
    }
}

pub struct TrendCanvas<'a> {
    pub channels: &'a HashMap<String, TrendChannel>,
    pub time_window_s: f64,
    pub now_s: f64,
}

/// Computes the Y-axis min/max bounds across enabled channels considering only visible points (`t >= min_x`).
pub fn compute_visible_y_range<'a>(
    channels: impl IntoIterator<Item = &'a TrendChannel>,
    min_x: f64,
) -> (f64, f64) {
    let mut min_y = 0.0_f64;
    let mut max_y = 100.0_f64;
    for ch in channels {
        if !ch.enabled {
            continue;
        }
        for &[t, y] in &ch.points {
            if t < min_x {
                continue;
            }
            if y < min_y {
                min_y = y;
            }
            if y > max_y {
                max_y = y;
            }
        }
    }
    (min_y, max_y)
}

impl<'a, Message> canvas::Program<Message> for TrendCanvas<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let width = bounds.width;
        let height = bounds.height;

        // 1. Draw canvas background
        frame.fill_rectangle(
            Point::ORIGIN,
            Size::new(width, height),
            StudioTheme::bg_base(theme),
        );

        let now_s = self.now_s;
        let min_x = (now_s - self.time_window_s).max(0.0);
        let max_x = (now_s + 0.5).max(self.time_window_s);
        let dx = (max_x - min_x).max(1.0);

        // Find Y range considering only visible points within the active window
        let (min_y, max_y) = compute_visible_y_range(self.channels.values(), min_x);
        let dy = (max_y - min_y).max(1.0);
        let axis_label_color = StudioTheme::text_muted(theme);

        // Margins for axes
        let pad_left = 48.0_f32;
        let pad_bottom = 24.0_f32;
        let pad_top = 10.0_f32;
        let pad_right = 16.0_f32;

        let plot_w = (width - pad_left - pad_right).max(10.0);
        let plot_h = (height - pad_top - pad_bottom).max(10.0);

        // 2. Draw Grid Lines
        let grid_color = if StudioTheme::is_dark(theme) {
            Color::from_rgba(1.0, 1.0, 1.0, 0.05)
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, 0.08)
        };
        let grid_stroke = Stroke::default().with_color(grid_color).with_width(1.0);

        for step in 0..=4 {
            let frac = step as f32 / 4.0;
            let y_pos = pad_top + plot_h * (1.0 - frac);
            let p1 = Point::new(pad_left, y_pos);
            let p2 = Point::new(pad_left + plot_w, y_pos);
            frame.stroke(&Path::line(p1, p2), grid_stroke);

            let val_label = min_y + (dy * frac as f64);
            frame.fill_text(canvas::Text {
                content: format!("{val_label:.1}"),
                position: Point::new(4.0, y_pos - 6.0),
                color: axis_label_color,
                size: iced::Pixels(10.0),
                ..Default::default()
            });
        }

        // Time axis labels
        for step in 0..=4 {
            let frac = step as f32 / 4.0;
            let x_pos = pad_left + plot_w * frac;
            let p1 = Point::new(x_pos, pad_top);
            let p2 = Point::new(x_pos, pad_top + plot_h);
            frame.stroke(&Path::line(p1, p2), grid_stroke);

            let t_label = min_x + (dx * frac as f64);
            frame.fill_text(canvas::Text {
                content: format!("{t_label:.0}s"),
                position: Point::new(x_pos - 10.0, pad_top + plot_h + 6.0),
                color: axis_label_color,
                size: iced::Pixels(10.0),
                ..Default::default()
            });
        }

        // 3. Draw Channel Data Lines (clipped cleanly to the plot area)
        for ch in self.channels.values() {
            if !ch.enabled || ch.points.len() < 2 {
                continue;
            }

            let path = Path::new(|builder| {
                let mut started = false;
                let mut prev: Option<[f64; 2]> = None;
                for &[t, val] in &ch.points {
                    if t < min_x {
                        prev = Some([t, val]);
                        continue;
                    }
                    if t > max_x {
                        break;
                    }
                    if !started
                        && let Some([pt, pval]) = prev
                        && t > pt
                    {
                        let frac = ((min_x - pt) / (t - pt)).clamp(0.0, 1.0);
                        let interp_y = pval + (val - pval) * frac;
                        let norm_y = ((interp_y - min_y) / dy) as f32;
                        let py = pad_top + plot_h * (1.0 - norm_y.clamp(0.0, 1.0));
                        builder.move_to(Point::new(pad_left, py));
                        started = true;
                    }
                    let norm_x = ((t - min_x) / dx) as f32;
                    let norm_y = ((val - min_y) / dy) as f32;

                    let px = pad_left + norm_x.clamp(0.0, 1.0) * plot_w;
                    let py = pad_top + plot_h * (1.0 - norm_y.clamp(0.0, 1.0));

                    if !started {
                        builder.move_to(Point::new(px, py));
                        started = true;
                    } else {
                        builder.line_to(Point::new(px, py));
                    }
                    prev = Some([t, val]);
                }
            });

            let line_stroke = Stroke::default().with_color(ch.color).with_width(2.0);

            frame.stroke(&path, line_stroke);
        }

        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trend_visible_y_range_ignores_expired_points() {
        let mut ch = TrendChannel::new("Tank_Temp".to_string(), Color::WHITE);
        // Expired outlier outside the active time window [10.0..]
        ch.points.push_back([1.0, 9999.0]);
        ch.points.push_back([2.0, -500.0]);
        // Visible points inside the window
        ch.points.push_back([12.0, 20.0]);
        ch.points.push_back([15.0, 45.0]);

        let (min_y, max_y) = compute_visible_y_range(&[ch], 10.0);
        assert_eq!(min_y, 0.0);
        assert_eq!(max_y, 100.0);

        let mut ch2 = TrendChannel::new("Pressure".to_string(), Color::WHITE);
        ch2.points.push_back([2.0, -900.0]);
        ch2.points.push_back([14.0, 250.0]);
        let (min_y2, max_y2) = compute_visible_y_range(&[ch2], 10.0);
        assert_eq!(min_y2, 0.0);
        assert_eq!(max_y2, 250.0);
    }

    #[test]
    fn test_trend_pause_freezes_clock_and_resumes_continuously() {
        let mut plotter = TrendPlotter::default();
        assert!(!plotter.paused);
        assert!(plotter.paused_at_s.is_none());

        plotter.toggle_pause();
        assert!(plotter.paused);
        let frozen_t1 = plotter.current_time_s();
        std::thread::sleep(std::time::Duration::from_millis(25));
        let frozen_t2 = plotter.current_time_s();
        assert!((frozen_t2 - frozen_t1).abs() < f64::EPSILON);

        plotter.toggle_pause();
        assert!(!plotter.paused);
        let resumed_t = plotter.current_time_s();
        assert!(resumed_t >= frozen_t1 && resumed_t < frozen_t1 + 0.02);

        plotter.toggle_pause();
        plotter.clear_all();
        assert_eq!(plotter.paused_at_s, Some(0.0));
        assert_eq!(plotter.current_time_s(), 0.0);
    }
}
