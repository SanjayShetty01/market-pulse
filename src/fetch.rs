use crate::config::StockConfig;
use chrono::{DateTime, FixedOffset, NaiveDate};
use yahoo_finance_api as yahoo;

// ---------------------------------------------------------------------------
// Public result types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct StockData {
    pub current: f64,
    pub prev_close: f64,
    pub day_low: f64,
    pub day_low_pct: f64,
    pub current_pct: f64,
}

#[derive(Debug, Clone)]
pub struct StockResult {
    pub stock: StockConfig,
    pub data: Result<StockData, String>,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn exchange_date(unix_ts: i64, gmt_offset_secs: i32) -> Option<NaiveDate> {
    let offset = FixedOffset::east_opt(gmt_offset_secs)?;
    DateTime::from_timestamp(unix_ts, 0).map(|dt| dt.with_timezone(&offset).date_naive())
}

/// Derive the previous session's close from daily OHLC bars strictly before
/// the exchange-local date of the current quote.
///
/// We avoid trusting `meta.chart_previous_close` because `get_latest_quotes`
/// in `yahoo_finance_api` actually requests `range=1mo` (making
/// `chart_previous_close` ~1 month old), and we prefer daily bars over
/// `meta.previous_close` because Yahoo occasionally serves a stale
/// `previousClose` (1 session behind) for NSE indices.
fn extract_prev_close(meta: &yahoo::YMetaData, quotes: &[yahoo::Quote]) -> Option<f64> {
    let session_ts = meta
        .regular_market_time
        .map(i64::from)
        .unwrap_or_else(|| i64::from(meta.current_trading_period.regular.start));

    if let Some(session_date) = exchange_date(session_ts, meta.gmtoffset) {
        let from_bars = quotes
            .iter()
            .filter(|q| {
                q.close > 0.0
                    && exchange_date(q.timestamp, meta.gmtoffset)
                        .is_some_and(|d| d < session_date)
            })
            .max_by_key(|q| q.timestamp)
            .map(|q| q.close);

        if from_bars.is_some() {
            return from_bars;
        }
    }

    // Safe fallback only if no prior daily bar exists (never chart_previous_close).
    meta.previous_close.filter(|&p| p > 0.0)
}

// ---------------------------------------------------------------------------
// Data fetching (via yahoo_finance_api crate)
// ---------------------------------------------------------------------------

pub async fn get_stock_data(ticker: &str) -> Result<StockData, String> {
    let provider = yahoo::YahooConnector::new()
        .map_err(|e| format!("Failed to create Yahoo connector: {}", e))?;

    // Request 1 month of daily bars so we always have the prior trading
    // session's close even across long holidays.
    let response = provider
        .get_quote_range(ticker, "1d", "1mo")
        .await
        .map_err(|e| format!("Yahoo API error for {}: {}", ticker, e))?;

    let meta = response
        .metadata()
        .map_err(|e| format!("No metadata for {}: {}", ticker, e))?;
    let quotes = response
        .quotes()
        .map_err(|e| format!("No quotes for {}: {}", ticker, e))?;

    let prev_close = extract_prev_close(&meta, &quotes).unwrap_or(0.0);
    let current = meta.regular_market_price.unwrap_or(0.0);
    let day_low = meta.regular_market_day_low.unwrap_or(0.0);

    if prev_close == 0.0 || current == 0.0 || day_low == 0.0 {
        return Err(format!(
            "Invalid data for {}: prev={:.2} current={:.2} day_low={:.2}",
            ticker, prev_close, current, day_low
        ));
    }

    let day_low_pct = ((day_low - prev_close) / prev_close) * 100.0;
    let current_pct = ((current - prev_close) / prev_close) * 100.0;

    Ok(StockData {
        current,
        prev_close,
        day_low,
        day_low_pct,
        current_pct,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quote(unix_ts: i64, close: f64) -> yahoo::Quote {
        yahoo::Quote {
            timestamp: unix_ts,
            open: close,
            high: close,
            low: close,
            volume: 0,
            close,
            adjclose: close,
        }
    }

    fn meta_ist(regular_market_time: u32, previous_close: Option<f64>) -> yahoo::YMetaData {
        yahoo::YMetaData {
            gmtoffset: 19_800,
            regular_market_time: Some(regular_market_time),
            previous_close,
            chart_previous_close: Some(26_150.55), // 1-month-old close
            ..Default::default()
        }
    }

    #[test]
    fn uses_last_daily_bar_before_session_date_even_if_meta_previous_close_is_stale() {
        // 2026-12-30 15:41:23 IST
        let meta = meta_ist(1_798_625_483, Some(25_390.70));
        let quotes = vec![
            quote(1_798_429_500, 25_390.65), // 2026-12-28 09:15 IST
            quote(1_798_515_900, 25_274.85), // 2026-12-29 09:15 IST
            quote(1_798_602_300, 25_078.65), // 2026-12-30 09:15 IST (today)
        ];

        assert_eq!(extract_prev_close(&meta, &quotes), Some(25_274.85));
    }

    #[test]
    fn never_falls_back_to_chart_previous_close() {
        let meta = meta_ist(1_798_625_483, None);
        let quotes = vec![quote(1_798_602_300, 25_078.65)]; // only today's bar

        assert_eq!(extract_prev_close(&meta, &quotes), None);
    }

    #[test]
    fn falls_back_to_meta_previous_close_when_no_prior_bar_exists() {
        let meta = meta_ist(1_798_625_483, Some(25_274.85));
        let quotes = vec![quote(1_798_602_300, 25_078.65)];

        assert_eq!(extract_prev_close(&meta, &quotes), Some(25_274.85));
    }
}
