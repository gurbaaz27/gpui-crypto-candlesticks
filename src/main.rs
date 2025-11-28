use anyhow::Result;
use async_tungstenite::async_std::connect_async;
use chrono::{DateTime, TimeZone, Utc};
use futures_util::StreamExt;
use gpui::*;
use gpui_component::Root;
use serde::Deserialize;
use std::time::Duration;

// ============================================================================
// Data Structures
// ============================================================================

#[derive(Clone, Debug)]
pub struct Candle {
    pub timestamp: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub is_closed: bool,
}

impl Candle {
    pub fn is_bullish(&self) -> bool {
        self.close >= self.open
    }

    pub fn body_top(&self) -> f64 {
        self.open.max(self.close)
    }

    pub fn body_bottom(&self) -> f64 {
        self.open.min(self.close)
    }
}

// Binance WebSocket Kline Message Structure
#[derive(Debug, Deserialize)]
pub struct KlineMessage {
    #[serde(rename = "e")]
    pub event_type: String,
    #[serde(rename = "E")]
    pub event_time: i64,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "k")]
    pub kline: KlineData,
}

#[derive(Debug, Deserialize)]
pub struct KlineData {
    #[serde(rename = "t")]
    pub start_time: i64,
    #[serde(rename = "T")]
    pub close_time: i64,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "i")]
    pub interval: String,
    #[serde(rename = "o")]
    pub open: String,
    #[serde(rename = "c")]
    pub close: String,
    #[serde(rename = "h")]
    pub high: String,
    #[serde(rename = "l")]
    pub low: String,
    #[serde(rename = "v")]
    pub volume: String,
    #[serde(rename = "x")]
    pub is_closed: bool,
}

impl From<&KlineData> for Candle {
    fn from(kline: &KlineData) -> Self {
        Candle {
            timestamp: kline.start_time,
            open: kline.open.parse().unwrap_or(0.0),
            high: kline.high.parse().unwrap_or(0.0),
            low: kline.low.parse().unwrap_or(0.0),
            close: kline.close.parse().unwrap_or(0.0),
            volume: kline.volume.parse().unwrap_or(0.0),
            is_closed: kline.is_closed,
        }
    }
}

// ============================================================================
// Theme Colors (Binance-style dark theme)
// ============================================================================

const BG_PRIMARY: u32 = 0x0b0e11;
const BG_SECONDARY: u32 = 0x1e2329;
const BG_TERTIARY: u32 = 0x2b3139;
const TEXT_PRIMARY: u32 = 0xeaecef;
const TEXT_SECONDARY: u32 = 0x848e9c;
const GREEN_BULLISH: u32 = 0x0ecb81;
const RED_BEARISH: u32 = 0xf6465d;
const YELLOW_MA7: u32 = 0xf0b90b;
const PINK_MA25: u32 = 0xe377c2;
const PURPLE_MA99: u32 = 0x9467bd;
const BORDER_COLOR: u32 = 0x2b3139;

// ============================================================================
// Candlestick Chart Component
// ============================================================================

pub struct CandlestickChart {
    candles: Vec<Candle>,
    visible_candles: usize,
}

impl CandlestickChart {
    pub fn new(candles: Vec<Candle>) -> Self {
        Self {
            candles,
            visible_candles: 60, // Show last 60 candles
        }
    }

    fn get_visible_candles(&self) -> &[Candle] {
        let len = self.candles.len();
        if len <= self.visible_candles {
            &self.candles
        } else {
            &self.candles[len - self.visible_candles..]
        }
    }

    fn get_price_range(&self) -> (f64, f64) {
        let candles = self.get_visible_candles();
        if candles.is_empty() {
            return (0.0, 100000.0);
        }

        let min_price = candles.iter().map(|c| c.low).fold(f64::MAX, f64::min);
        let max_price = candles.iter().map(|c| c.high).fold(f64::MIN, f64::max);

        // Add 2% padding
        let padding = (max_price - min_price) * 0.02;
        (min_price - padding, max_price + padding)
    }

    fn price_to_y(&self, price: f64, chart_height: f64, min_price: f64, max_price: f64) -> f64 {
        let range = max_price - min_price;
        if range == 0.0 {
            return chart_height / 2.0;
        }
        chart_height - ((price - min_price) / range * chart_height)
    }

    fn render_candle(
        &self,
        candle: &Candle,
        index: usize,
        candle_width: f64,
        chart_height: f64,
        min_price: f64,
        max_price: f64,
    ) -> impl IntoElement {
        let color = if candle.is_bullish() {
            rgb(GREEN_BULLISH)
        } else {
            rgb(RED_BEARISH)
        };

        let wick_top = self.price_to_y(candle.high, chart_height, min_price, max_price);
        let wick_bottom = self.price_to_y(candle.low, chart_height, min_price, max_price);
        let body_top = self.price_to_y(candle.body_top(), chart_height, min_price, max_price);
        let body_bottom = self.price_to_y(candle.body_bottom(), chart_height, min_price, max_price);

        let wick_height = (wick_bottom - wick_top).max(1.0);
        let body_height = (body_bottom - body_top).max(1.0);

        let x_offset = index as f64 * candle_width;
        let body_width = (candle_width - 2.0).max(2.0);

        div()
            .absolute()
            .left(px(x_offset as f32))
            .top(px(0.0))
            .w(px(candle_width as f32))
            .h(px(chart_height as f32))
            // Wick (thin vertical line)
            .child(
                div()
                    .absolute()
                    .left(px((candle_width / 2.0 - 0.5) as f32))
                    .top(px(wick_top as f32))
                    .w(px(1.0))
                    .h(px(wick_height as f32))
                    .bg(color),
            )
            // Body (thicker rectangle)
            .child(
                div()
                    .absolute()
                    .left(px(1.0))
                    .top(px(body_top as f32))
                    .w(px(body_width as f32))
                    .h(px(body_height as f32))
                    .bg(color),
            )
    }

    fn render_y_axis(&self, chart_height: f64, min_price: f64, max_price: f64) -> impl IntoElement {
        let num_labels = 6;
        let price_step = (max_price - min_price) / (num_labels - 1) as f64;

        let labels: Vec<_> = (0..num_labels)
            .map(|i| {
                let price = max_price - (i as f64 * price_step);
                let y = self.price_to_y(price, chart_height, min_price, max_price);
                (price, y)
            })
            .collect();

        div()
            .w(px(80.0))
            .h(px(chart_height as f32))
            .relative()
            .children(labels.into_iter().map(|(price, y)| {
                div()
                    .absolute()
                    .right(px(8.0))
                    .top(px((y - 8.0) as f32))
                    .text_xs()
                    .text_color(rgb(TEXT_SECONDARY))
                    .child(format!("{:.2}", price))
            }))
    }

    fn render_x_axis(&self, chart_width: f64, candle_width: f64) -> impl IntoElement {
        let candles = self.get_visible_candles();
        let num_labels = 6.min(candles.len());

        if num_labels == 0 || candles.is_empty() {
            return div().h(px(24.0));
        }

        let step = candles.len() / num_labels.max(1);

        let labels: Vec<_> = (0..num_labels)
            .filter_map(|i| {
                let idx = i * step;
                candles.get(idx).map(|c| {
                    let x = idx as f64 * candle_width + candle_width / 2.0;
                    let dt = Utc.timestamp_millis_opt(c.timestamp).unwrap();
                    let time_str = dt.format("%H:%M").to_string();
                    (x, time_str)
                })
            })
            .collect();

        div()
            .h(px(24.0))
            .w(px(chart_width as f32))
            .relative()
            .border_t_1()
            .border_color(rgb(BORDER_COLOR))
            .children(labels.into_iter().map(|(x, time)| {
                div()
                    .absolute()
                    .left(px(x as f32))
                    .top(px(4.0))
                    .text_xs()
                    .text_color(rgb(TEXT_SECONDARY))
                    .child(time)
            }))
    }
}

impl IntoElement for CandlestickChart {
    type Element = Div;

    fn into_element(self) -> Self::Element {
        let chart_height = 400.0;
        let chart_width = 800.0;
        let (min_price, max_price) = self.get_price_range();

        let visible_candles = self.get_visible_candles();
        let candle_width = if visible_candles.is_empty() {
            10.0
        } else {
            chart_width / visible_candles.len() as f64
        };

        div()
            .flex()
            .flex_row()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        // Chart area
                        div()
                            .relative()
                            .w(px(chart_width as f32))
                            .h(px(chart_height as f32))
                            .bg(rgb(BG_PRIMARY))
                            .border_1()
                            .border_color(rgb(BORDER_COLOR))
                            .overflow_hidden()
                            .children(visible_candles.iter().enumerate().map(|(i, candle)| {
                                self.render_candle(
                                    candle,
                                    i,
                                    candle_width,
                                    chart_height,
                                    min_price,
                                    max_price,
                                )
                            })),
                    )
                    .child(self.render_x_axis(chart_width, candle_width)),
            )
            .child(self.render_y_axis(chart_height, min_price, max_price))
    }
}

// ============================================================================
// Main Application
// ============================================================================

pub struct BinanceTracker {
    candles: Vec<Candle>,
    is_connected: bool,
    current_price: f64,
    price_change: f64,
    price_change_percent: f64,
    high_24h: f64,
    low_24h: f64,
    ma7: f64,
    ma25: f64,
    ma99: f64,
    last_update: Option<DateTime<Utc>>,
}

impl BinanceTracker {
    pub fn new() -> Self {
        Self {
            candles: Vec::new(),
            is_connected: false,
            current_price: 0.0,
            price_change: 0.0,
            price_change_percent: 0.0,
            high_24h: 0.0,
            low_24h: 0.0,
            ma7: 0.0,
            ma25: 0.0,
            ma99: 0.0,
            last_update: None,
        }
    }

    fn calculate_ma(&self, period: usize) -> f64 {
        if self.candles.len() < period {
            return 0.0;
        }
        let sum: f64 = self.candles[self.candles.len() - period..]
            .iter()
            .map(|c| c.close)
            .sum();
        sum / period as f64
    }

    fn update_indicators(&mut self) {
        self.ma7 = self.calculate_ma(7);
        self.ma25 = self.calculate_ma(25);
        self.ma99 = self.calculate_ma(99);

        if let Some(candle) = self.candles.last() {
            self.current_price = candle.close;
        }

        // Calculate 24h high/low from available candles
        if !self.candles.is_empty() {
            self.high_24h = self.candles.iter().map(|c| c.high).fold(f64::MIN, f64::max);
            self.low_24h = self.candles.iter().map(|c| c.low).fold(f64::MAX, f64::min);
        }

        // Calculate price change from first candle
        if self.candles.len() > 1 {
            let first_close = self.candles.first().map(|c| c.close).unwrap_or(0.0);
            let last_close = self.candles.last().map(|c| c.close).unwrap_or(0.0);
            self.price_change = last_close - first_close;
            if first_close > 0.0 {
                self.price_change_percent = (self.price_change / first_close) * 100.0;
            }
        }
    }

    pub fn update_candle(&mut self, candle: Candle) {
        // Find existing candle with same timestamp or add new one
        if let Some(existing) = self
            .candles
            .iter_mut()
            .find(|c| c.timestamp == candle.timestamp)
        {
            *existing = candle;
        } else {
            self.candles.push(candle);
            // Keep only last 500 candles
            if self.candles.len() > 500 {
                self.candles.remove(0);
            }
        }

        self.last_update = Some(Utc::now());
        self.update_indicators();
    }

    fn render_header(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        let price_color = if self.price_change >= 0.0 {
            rgb(GREEN_BULLISH)
        } else {
            rgb(RED_BEARISH)
        };

        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_6()
            .px_4()
            .py_3()
            .bg(rgb(BG_SECONDARY))
            .border_b_1()
            .border_color(rgb(BORDER_COLOR))
            // Symbol and price
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("BTCUSDT"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .px_1()
                                    .py_px()
                                    .bg(rgb(BG_TERTIARY))
                                    .rounded_sm()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child("Perpetual"),
                            ),
                    )
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(price_color)
                            .child(format!("{:.2}", self.current_price)),
                    ),
            )
            // Price change
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("24h Change"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(price_color)
                            .child(format!(
                                "{:+.2} {:+.2}%",
                                self.price_change, self.price_change_percent
                            )),
                    ),
            )
            // 24h High
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("24h High"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(format!("{:.2}", self.high_24h)),
                    ),
            )
            // 24h Low
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("24h Low"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(format!("{:.2}", self.low_24h)),
                    ),
            )
            // MA Indicators
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_4()
                    .ml_auto()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(YELLOW_MA7))
                                    .child("MA(7)"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(YELLOW_MA7))
                                    .child(format!("{:.2}", self.ma7)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(PINK_MA25))
                                    .child("MA(25)"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(PINK_MA25))
                                    .child(format!("{:.2}", self.ma25)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(PURPLE_MA99))
                                    .child("MA(99)"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(PURPLE_MA99))
                                    .child(format!("{:.2}", self.ma99)),
                            ),
                    ),
            )
    }

    fn render_status_bar(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        let status_color = if self.is_connected {
            rgb(GREEN_BULLISH)
        } else {
            rgb(RED_BEARISH)
        };

        let status_text = if self.is_connected {
            "Connected"
        } else {
            "Disconnected"
        };

        let last_update_text = self
            .last_update
            .map(|dt| dt.format("%H:%M:%S").to_string())
            .unwrap_or_else(|| "N/A".to_string());

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px_4()
            .py_2()
            .bg(rgb(BG_SECONDARY))
            .border_t_1()
            .border_color(rgb(BORDER_COLOR))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(8.0))
                            .h(px(8.0))
                            .rounded_full()
                            .bg(status_color),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(status_text),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("Last Update:"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(last_update_text),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(TEXT_SECONDARY))
                    .child(format!("Candles: {}", self.candles.len())),
            )
    }
}

impl Render for BinanceTracker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chart = CandlestickChart::new(self.candles.clone());

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(BG_PRIMARY))
            .text_color(rgb(TEXT_PRIMARY))
            // Header
            .child(self.render_header(cx))
            // Chart area
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_4()
                    .child(chart),
            )
            // Status bar
            .child(self.render_status_bar(cx))
    }
}

// ============================================================================
// WebSocket Connection
// ============================================================================

async fn connect_binance_ws(
    entity: Entity<BinanceTracker>,
    mut cx: AsyncApp,
) -> Result<()> {
    let url = "wss://fstream.binance.com/ws/btcusdt@kline_1m";

    // Mark as connecting
    entity
        .update(&mut cx, |tracker, cx| {
            tracker.is_connected = false;
            cx.notify();
        })
        .ok();

    let (ws_stream, _) = connect_async(url).await?;
    let (_, mut read) = ws_stream.split();

    // Mark as connected
    entity
        .update(&mut cx, |tracker, cx| {
            tracker.is_connected = true;
            cx.notify();
        })
        .ok();

    while let Some(msg) = read.next().await {
        match msg {
            Ok(async_tungstenite::tungstenite::Message::Text(text)) => {
                if let Ok(kline_msg) = serde_json::from_str::<KlineMessage>(&text) {
                    let candle = Candle::from(&kline_msg.kline);
                    entity
                        .update(&mut cx, |tracker, cx| {
                            tracker.update_candle(candle);
                            cx.notify();
                        })
                        .ok();
                }
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("WebSocket error: {}", e);
                break;
            }
        }
    }

    // Mark as disconnected
    entity
        .update(&mut cx, |tracker, cx| {
            tracker.is_connected = false;
            cx.notify();
        })
        .ok();

    Ok(())
}

// ============================================================================
// Main Entry Point
// ============================================================================

fn main() {
    let app = Application::new();

    app.run(move |cx: &mut App| {
        // Initialize gpui-component
        gpui_component::init(cx);

        let bounds = Bounds::centered(None, size(px(1000.0), px(600.0)), cx);

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Binance L1 Trade Tracker - BTCUSDT Perpetual".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let tracker = cx.new(|_| BinanceTracker::new());

                // Start WebSocket connection in background
                let tracker_entity = tracker.clone();
                cx.spawn(|cx: &mut AsyncApp| {
                    let cx = cx.clone();
                    async move {
                        loop {
                            if let Err(e) = connect_binance_ws(tracker_entity.clone(), cx.clone()).await
                            {
                                eprintln!("WebSocket connection failed: {}", e);
                            }
                            // Wait before reconnecting using smol timer (gpui's async runtime)
                            smol::Timer::after(Duration::from_secs(5)).await;
                        }
                    }
                })
                .detach();

                cx.new(|cx| Root::new(tracker, window, cx))
            },
        )
        .unwrap();
    });
}
