//! Bengali / Arabic / RTL OCR Benchmark & Scoring Engine (`Q037`).
//!
//! Provides exact Unicode-scalar Character Error Rate (CER), Word Error Rate (WER),
//! per-script aggregation, and engine ranking so OCR backends (`ONNX PP-OCR`, `Tesseract`,
//! `Apple Vision`, `WinRT OCR`) are compared empirically on the same golden dataset.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// OCR backend identifiers evaluated in the `Q037` benchmark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrEngineId {
    OnnxPpOcr,
    Tesseract,
    AppleVision,
    WinRtOcr,
}

/// Single ground-truth vs. predicted OCR sample.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrBenchmarkSample {
    pub id: String,
    pub script: String,
    pub ground_truth: String,
    pub predicted: String,
}

/// Aggregated accuracy metrics for one OCR engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrBenchmarkReport {
    pub engine: OcrEngineId,
    pub sample_count: usize,
    pub mean_cer: f64,
    pub mean_wer: f64,
    pub exact_match_rate: f64,
    pub per_script_cer: BTreeMap<String, f64>,
}

/// Computes Levenshtein edit distance over arbitrary `PartialEq` slices.
fn edit_distance<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0usize; b.len() + 1];

    for (i, ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            let del = prev[j + 1] + 1;
            let ins = curr[j] + 1;
            let sub = prev[j] + cost;
            curr[j + 1] = del.min(ins).min(sub);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}

/// Unicode-scalar Character Error Rate (`edit_distance / ground_truth_len`).
pub fn character_error_rate(ground_truth: &str, predicted: &str) -> f64 {
    let gt: Vec<char> = ground_truth.trim().chars().collect();
    let pr: Vec<char> = predicted.trim().chars().collect();
    if gt.is_empty() {
        return if pr.is_empty() { 0.0 } else { 1.0 };
    }
    edit_distance(&gt, &pr) as f64 / gt.len() as f64
}

/// Whitespace-tokenized Word Error Rate (`edit_distance / ground_truth_words`).
pub fn word_error_rate(ground_truth: &str, predicted: &str) -> f64 {
    let gt: Vec<&str> = ground_truth.split_whitespace().collect();
    let pr: Vec<&str> = predicted.split_whitespace().collect();
    if gt.is_empty() {
        return if pr.is_empty() { 0.0 } else { 1.0 };
    }
    edit_distance(&gt, &pr) as f64 / gt.len() as f64
}

/// Scores a set of OCR benchmark samples for a single engine.
pub fn score_engine_samples(
    engine: OcrEngineId,
    samples: &[OcrBenchmarkSample],
) -> OcrBenchmarkReport {
    if samples.is_empty() {
        return OcrBenchmarkReport {
            engine,
            sample_count: 0,
            mean_cer: 0.0,
            mean_wer: 0.0,
            exact_match_rate: 0.0,
            per_script_cer: BTreeMap::new(),
        };
    }

    let mut total_char_err = 0.0;
    let mut total_word_err = 0.0;
    let mut exact = 0usize;
    let mut script_acc: BTreeMap<String, (f64, usize)> = BTreeMap::new();

    for sample in samples {
        let cer = character_error_rate(&sample.ground_truth, &sample.predicted);
        let wer = word_error_rate(&sample.ground_truth, &sample.predicted);
        total_char_err += cer;
        total_word_err += wer;
        if sample.ground_truth.trim() == sample.predicted.trim() {
            exact += 1;
        }
        let entry = script_acc.entry(sample.script.clone()).or_insert((0.0, 0));
        entry.0 += cer;
        entry.1 += 1;
    }

    let count = samples.len() as f64;
    let per_script_cer = script_acc
        .into_iter()
        .map(|(script, (sum, n))| (script, sum / n as f64))
        .collect();

    OcrBenchmarkReport {
        engine,
        sample_count: samples.len(),
        mean_cer: total_char_err / count,
        mean_wer: total_word_err / count,
        exact_match_rate: exact as f64 / count,
        per_script_cer,
    }
}

/// Ranks OCR engine reports from lowest (best) to highest `mean_cer`.
pub fn rank_ocr_engines(reports: &[OcrBenchmarkReport]) -> Vec<&OcrBenchmarkReport> {
    let mut ranked: Vec<&OcrBenchmarkReport> = reports.iter().collect();
    ranked.sort_by(|a, b| a.mean_cer.total_cmp(&b.mean_cer));
    ranked
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn computes_exact_unicode_cer_and_wer_for_bengali_and_arabic() {
        assert!((character_error_rate("স্বাগতম", "স্বাগতম") - 0.0).abs() < f64::EPSILON);
        assert!((word_error_rate("ফাইল সংরক্ষণ করুন", "ফাইল সংরক্ষণ করুন") - 0.0).abs() < f64::EPSILON);
        assert!((word_error_rate("تأكيد حذف الملف", "تأكيد حذف") - (1.0 / 3.0)).abs() < 1e-9);
        assert!(character_error_rate("ফাইল সংরক্ষণ করুন", "ফাইল সংরক্ষণ") > 0.0);
    }

    #[test]
    fn scores_and_ranks_engines_across_scripts() {
        let best_samples = vec![
            OcrBenchmarkSample {
                id: "bn-1".to_owned(),
                script: "bengali".to_owned(),
                ground_truth: "ফাইল সংরক্ষণ করুন".to_owned(),
                predicted: "ফাইল সংরক্ষণ করুন".to_owned(),
            },
            OcrBenchmarkSample {
                id: "ar-1".to_owned(),
                script: "arabic".to_owned(),
                ground_truth: "تأكيد حذف الملف".to_owned(),
                predicted: "تأكيد حذف الملف".to_owned(),
            },
        ];
        let weaker_samples = vec![
            OcrBenchmarkSample {
                id: "bn-1".to_owned(),
                script: "bengali".to_owned(),
                ground_truth: "ফাইল সংরক্ষণ করুন".to_owned(),
                predicted: "ফাইল সংরক্ষণ".to_owned(),
            },
            OcrBenchmarkSample {
                id: "ar-1".to_owned(),
                script: "arabic".to_owned(),
                ground_truth: "تأكيد حذف الملف".to_owned(),
                predicted: "تأكيد حذف".to_owned(),
            },
        ];

        let r1 = score_engine_samples(OcrEngineId::Tesseract, &weaker_samples);
        let r2 = score_engine_samples(OcrEngineId::AppleVision, &best_samples);
        assert!((r2.exact_match_rate - 1.0).abs() < f64::EPSILON);
        assert!(r1.mean_cer > r2.mean_cer);
        assert!(r1.per_script_cer.contains_key("bengali"));
        assert!(r1.per_script_cer.contains_key("arabic"));

        let reports = [r1, r2];
        let ranked = rank_ocr_engines(&reports);
        assert_eq!(ranked[0].engine, OcrEngineId::AppleVision);
        assert_eq!(ranked[1].engine, OcrEngineId::Tesseract);
    }
}
