use crate::config::StockConfig;
use serde::Deserialize;
use std::time::Duration;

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
// Yahoo Finance response shapes (private)
// ---------------------------------------------------------------------------

#[derive(Deserialize, Debug)]
#[allow(non_snake_case)]
struct YahooQuoteResult {
    regularMarketPreviousClose: Option<f64>,
    regularMarketPrice: Option<f64>,
    regularMarketDayLow: Option<f64>,
}

#[derive(Deserialize, Debug)]
struct YahooQuoteResponse {
    result: Vec<YahooQuoteResult>,
}

#[derive(Deserialize, Debug)]
#[allow(non_snake_case)]
struct YahooRoot {
    quoteResponse: YahooQuoteResponse,
}

// ---------------------------------------------------------------------------
// Data fetching
// ---------------------------------------------------------------------------

pub async fn get_stock_data(ticker: &str) -> Result<StockData, String> {
    let url = format!(
        "https://query2.finance.yahoo.com/v7/finance/quote?symbols={}",
        ticker
    );

    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let res = client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status()));
    }

    let root: YahooRoot = res
        .json()
        .await
        .map_err(|e| format!("JSON parse error: {}", e))?;

    if root.quoteResponse.result.is_empty() {
        return Err(format!("No quote data returned for {}", ticker));
    }

    let quote = &root.quoteResponse.result[0];

    let prev_close = quote.regularMarketPreviousClose.unwrap_or(0.0);
    let current = quote.regularMarketPrice.unwrap_or(0.0);
    let day_low = quote.regularMarketDayLow.unwrap_or(0.0);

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
