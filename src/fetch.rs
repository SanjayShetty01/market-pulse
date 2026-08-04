use crate::config::StockConfig;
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
// Data fetching (via yahoo_finance_api crate)
// ---------------------------------------------------------------------------

pub async fn get_stock_data(ticker: &str) -> Result<StockData, String> {
    let provider = yahoo::YahooConnector::new()
        .map_err(|e| format!("Failed to create Yahoo connector: {}", e))?;

    // get_latest_quotes uses the v8/chart endpoint which handles auth internally
    let response = provider
        .get_latest_quotes(ticker, "1d")
        .await
        .map_err(|e| format!("Yahoo API error for {}: {}", ticker, e))?;

    let meta = response
        .metadata()
        .map_err(|e| format!("No metadata for {}: {}", ticker, e))?;

    let prev_close = meta
        .previous_close
        .or(meta.chart_previous_close)
        .unwrap_or(0.0);
    let current = meta
        .regular_market_price
        .unwrap_or(0.0);
    let day_low = meta
        .regular_market_day_low
        .unwrap_or(0.0);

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
