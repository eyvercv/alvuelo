//! Grades, waits and picks for a set of languages: the recommendation method
//! of `@handy-computer/models` 0.5.0 (MIT), bound to the bundled catalog.

use std::collections::HashSet;

use super::{language_identity, transcription_models, CatalogModel, CATALOG, ROOT};

/// The wait cutoffs of the speed bars, in seconds: four bars under 2 s...
pub const SPEED_CUTOFFS: [f64; 4] = [2.0, 3.5, 7.5, 20.0];
/// Max error % of the grades A to D; F is beyond.
pub const GRADE_CEILINGS: [(char, f64); 4] = [('A', 5.0), ('B', 10.0), ('C', 20.0), ('D', 30.0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Recommended,
    Faster,
    Accurate,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Grade {
    Measured { letter: char, label: String },
    /// The model hears the language but nobody has measured how well.
    Unmeasured,
    /// The model doesn't hear the language.
    Unsupported,
}

pub fn grade_for_error(error: f64) -> Grade {
    let step = 2f64.cbrt();
    let Some((letter, ceiling)) = GRADE_CEILINGS.iter().find(|(_, max)| error < *max) else {
        return Grade::Measured {
            letter: 'F',
            label: "F".into(),
        };
    };
    let sign = match letter {
        'D' => "",
        _ if error < ceiling / step.powi(2) => "+",
        _ if error < ceiling / step => "",
        _ => "−",
    };
    Grade::Measured {
        letter: *letter,
        label: format!("{letter}{sign}"),
    }
}

/// Bars (0–4) a wait earns; none for an unmeasured model.
pub fn speed_level(wait: Option<f64>) -> usize {
    wait.map_or(0, |w| SPEED_CUTOFFS.iter().filter(|c| w < **c).count())
}

struct Method {
    dictation: f64,
    speed_trade: f64,
    error_offset: f64,
    instant: f64,
    worst_weight: f64,
    streaming_discount: f64,
    overall_wait: f64,
    max_error: f64,
    cpu_wait: f64,
    accurate_wait: f64,
}

/// `methodology` in catalog.json; a test keeps the two equal.
const METHOD: Method = Method {
    dictation: 30.0,
    speed_trade: 0.2,
    error_offset: 3.0,
    instant: 1.5,
    worst_weight: 0.5,
    streaming_discount: 0.05,
    overall_wait: 5.0,
    max_error: 20.0,
    cpu_wait: 4.0,
    accurate_wait: 10.0,
};

/// Slower than the recommended model's budget; under 5 s of speech isn't judged.
pub fn is_too_slow(speech: f64, wait: f64) -> bool {
    speech >= 5.0 && speech / wait.max(0.05) < METHOD.dictation / METHOD.overall_wait
}

fn hears(model: &CatalogModel, language: &str) -> bool {
    let wanted = language_identity(language);
    model
        .languages
        .iter()
        .any(|l| language_identity(l) == wanted)
}

fn error_of(model: &CatalogModel, language: &str) -> Option<f64> {
    Some(
        ROOT.results
            .get(&model.id)?
            .accuracy
            .get(&language_identity(language))?
            .error,
    )
}

fn waits(model: &CatalogModel) -> (Option<f64>, Option<f64>) {
    let seconds = |rtf: Option<f64>| rtf.filter(|r| *r > 0.0).map(|r| METHOD.dictation / r);
    ROOT.results
        .get(&model.id)
        .map_or((None, None), |r| {
            (
                seconds(r.performance.accelerated),
                seconds(r.performance.cpu),
            )
        })
}

fn geo_mean(errors: &[f64]) -> f64 {
    (errors.iter().map(|e| e.ln()).sum::<f64>() / errors.len() as f64).exp()
}

/// The geometric mean of the errors, when every language is measured.
fn average_error(model: &CatalogModel, languages: &[String]) -> Option<f64> {
    let errors: Option<Vec<f64>> = languages.iter().map(|l| error_of(model, l)).collect();
    errors.filter(|e| !e.is_empty()).map(|e| geo_mean(&e))
}

/// Several of the languages are ones the detector can't tell apart.
fn needs_manual_language(model: &CatalogModel, languages: &[String]) -> bool {
    let heard: HashSet<String> = model
        .languages
        .iter()
        .map(|l| language_identity(l))
        .collect();
    if languages.len() < 2 || model.capabilities.language_detection || heard.len() < 2 {
        return false;
    }
    let Some(detector) = super::LANGUAGE_DETECTOR.as_ref() else {
        return true;
    };
    languages.iter().any(|l| {
        heard.contains(l) && !detector.labels.iter().any(|d| language_identity(d) == *l)
    })
}

struct Scored {
    model: &'static CatalogModel,
    error: f64,
    worst: f64,
    wait: f64,
    cpu_wait: Option<f64>,
    manual: bool,
    score: f64,
}

/// Lowest wins: a model three times as fast may make a fifth more errors.
fn best_score(error: f64, worst: f64, wait: f64, streaming: bool) -> f64 {
    let m = &METHOD;
    let mut accuracy = (1.0 - m.worst_weight) * error + m.worst_weight * worst;
    if streaming {
        accuracy *= 1.0 - m.streaming_discount;
    }
    let beta = (1.0 / (1.0 - m.speed_trade)).ln() / 3f64.ln();
    (accuracy + m.error_offset).ln() + beta * wait.max(m.instant).ln()
}

fn score(model: &'static CatalogModel, languages: &[String], cpu: bool) -> Option<Scored> {
    if !languages.iter().all(|l| hears(model, l)) {
        return None;
    }
    let errors: Vec<f64> = languages
        .iter()
        .map(|l| error_of(model, l))
        .collect::<Option<_>>()?;
    let (accelerated, cpu_wait) = waits(model);
    let wait = if cpu { cpu_wait } else { accelerated }?;
    let error = geo_mean(&errors);
    let worst = errors.iter().copied().fold(0.0, f64::max);
    Some(Scored {
        model,
        error,
        worst,
        wait,
        cpu_wait,
        manual: needs_manual_language(model, languages),
        score: best_score(error, worst, wait, model.capabilities.streaming),
    })
}

fn lowest<'a>(
    items: impl IntoIterator<Item = &'a Scored>,
    key: impl Fn(&Scored) -> f64,
) -> Option<&'a Scored> {
    items.into_iter().min_by(|a, b| key(a).total_cmp(&key(b)))
}

/// A model that writes while the person speaks has the text ready when they
/// stop, which the method's waits don't show: it's recommended if it hears
/// every language with a grade of A or B.
fn picks(languages: &[String]) -> Vec<(&'static CatalogModel, Role)> {
    let mut picks = picks_by_method(languages);
    let scored: Vec<Scored> = transcription_models()
        .filter(|m| m.curated && m.is_offered() && m.capabilities.streaming)
        .filter_map(|m| score(m, languages, false))
        .filter(|s| !s.manual && s.worst < GRADE_CEILINGS[1].1)
        // It must keep up on a processor alone.
        .filter(|s| s.cpu_wait.is_some_and(|w| w <= METHOD.accurate_wait))
        .collect();
    let Some(live) = lowest(&scored, |s| s.error).filter(|_| !languages.is_empty()) else {
        return picks;
    };
    // Nothing is faster than live, so only a more accurate one is left to offer.
    picks.retain(|(m, _)| m.id != live.model.id);
    let accurate = picks
        .iter()
        .find(|(_, role)| *role == Role::Accurate)
        .or(picks.first())
        .map(|(m, _)| *m)
        .filter(|m| average_error(m, languages).is_some_and(|e| e < live.error));
    std::iter::once((live.model, Role::Recommended))
        .chain(accurate.map(|m| (m, Role::Accurate)))
        .collect()
}

/// Recommended, faster and more accurate, one role per model.
fn picks_by_method(languages: &[String]) -> Vec<(&'static CatalogModel, Role)> {
    if languages.is_empty() {
        return Vec::new();
    }
    let curated = || transcription_models().filter(|m| m.curated && m.is_offered());
    let scored: Vec<Scored> = curated().filter_map(|m| score(m, languages, false)).collect();
    if scored.is_empty() {
        let speaking: Vec<_> = curated()
            .filter(|m| languages.iter().all(|l| hears(m, l)))
            .collect();
        return speaking
            .iter()
            .filter(|m| !needs_manual_language(m, languages))
            .min_by_key(|m| m.name.as_str())
            .or_else(|| speaking.iter().min_by_key(|m| m.name.as_str()))
            .map(|m| vec![(*m, Role::Recommended)])
            .unwrap_or_default();
    }
    let usable: Vec<&Scored> = scored
        .iter()
        .filter(|s| s.worst < METHOD.max_error)
        .collect();
    let automatic: Vec<&Scored> = usable.iter().copied().filter(|s| !s.manual).collect();
    let has_usable = !usable.is_empty();
    let pool: Vec<&Scored> = if !automatic.is_empty() {
        automatic
    } else if has_usable {
        usable
    } else {
        scored.iter().collect()
    };
    let within = |max: f64| pool.iter().copied().filter(move |s| s.wait <= max);
    let by_error = |s: &Scored| s.error;

    let overall = if has_usable {
        lowest(within(METHOD.overall_wait), |s| s.score)
            .or_else(|| lowest(within(METHOD.accurate_wait), |s| s.score))
            .or_else(|| lowest(pool.iter().copied(), |s| s.wait + s.error / 1000.0))
    } else {
        lowest(pool.iter().copied(), |s| s.worst + s.error / 1000.0)
    };
    let Some(overall) = overall else {
        return Vec::new();
    };
    let on_cpu = || pool.iter().copied().filter(|s| s.cpu_wait.is_some());
    let cpu = |s: &Scored| s.cpu_wait.unwrap_or(f64::MAX);
    let (fast, accurate) = if has_usable {
        (
            lowest(on_cpu().filter(|s| cpu(s) <= METHOD.cpu_wait), by_error)
                .or_else(|| lowest(on_cpu(), |s| cpu(s) + s.error / 1000.0))
                .unwrap_or(overall),
            lowest(within(METHOD.accurate_wait), by_error)
                .or_else(|| lowest(pool.iter().copied(), by_error))
                .unwrap_or(overall),
        )
    } else {
        (overall, overall)
    };
    let mut out: Vec<(&'static CatalogModel, Role)> = Vec::new();
    for (pick, role) in [
        (overall, Role::Recommended),
        (fast, Role::Faster),
        (accurate, Role::Accurate),
    ] {
        if !out.iter().any(|(m, _)| m.id == pick.model.id) {
            out.push((pick.model, role));
        }
    }
    out
}

/// What the catalog knows about one model, for the user's languages.
#[derive(Clone, Debug)]
pub struct Facts {
    pub curated: bool,
    pub role: Option<Role>,
    pub grades: Vec<Grade>,
    pub overall: Grade,
    /// Seconds after a 30-second dictation, on this kind of machine.
    pub wait: Option<f64>,
    /// The user's languages it doesn't hear.
    pub missing: Vec<String>,
    /// Lower fits better; picks first.
    pub rank: f64,
    pub error: Option<f64>,
}

/// Every offered model's facts, keyed by registry id. `languages` are
/// identities; `cpu` when this computer has no graphics chip to use.
pub fn facts(languages: &[String], cpu: bool) -> std::collections::HashMap<String, Facts> {
    let picks = picks(languages);
    let role_of = |id: &str| picks.iter().find(|(m, _)| m.id == id).map(|(_, r)| *r);
    let mut ranked: Vec<Scored> = transcription_models()
        .filter(|m| m.curated && m.is_offered())
        .filter_map(|m| score(m, languages, cpu))
        .collect();
    if ranked.iter().any(|s| s.worst <= METHOD.max_error) {
        ranked.retain(|s| s.worst <= METHOD.max_error);
    }
    ranked.sort_by(|a, b| a.score.total_cmp(&b.score));

    transcription_models()
        .filter(|m| m.is_offered())
        .zip(CATALOG.iter())
        .map(|(model, descriptor)| {
            let missing: Vec<String> = languages
                .iter()
                .filter(|l| !hears(model, l))
                .cloned()
                .collect();
            let error = average_error(model, languages);
            let role = role_of(&model.id);
            let rank = if let Some(role) = role {
                role as u8 as f64
            } else if !missing.is_empty() {
                1000.0 + missing.len() as f64 * 100.0 + error.unwrap_or(99.0)
            } else if let Some(i) = ranked.iter().position(|s| s.model.id == model.id) {
                10.0 + i as f64
            } else {
                200.0 + error.unwrap_or(99.0)
            };
            let grade = |l: &String| match error_of(model, l) {
                _ if !hears(model, l) => Grade::Unsupported,
                Some(e) => grade_for_error(e),
                None => Grade::Unmeasured,
            };
            let (accelerated, on_cpu) = waits(model);
            (
                descriptor.id.clone(),
                Facts {
                    curated: model.curated,
                    role,
                    grades: languages.iter().map(grade).collect(),
                    overall: if !missing.is_empty() {
                        Grade::Unsupported
                    } else {
                        error.map_or(Grade::Unmeasured, grade_for_error)
                    },
                    wait: if cpu { on_cpu } else { accelerated },
                    missing,
                    rank: if model.curated { rank } else { rank + 5000.0 },
                    error,
                },
            )
        })
        .collect()
}

/// No curated model hears this language well.
pub fn is_weak_language(language: &str) -> bool {
    !transcription_models()
        .filter(|m| m.curated && hears(m, language))
        .filter_map(|m| error_of(m, language))
        .any(|e| e < METHOD.max_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick_ids(languages: &[&str]) -> Vec<(String, Role)> {
        let languages: Vec<String> = languages.iter().map(|l| l.to_string()).collect();
        picks_by_method(&languages)
            .into_iter()
            .map(|(m, r)| (m.id.clone(), r))
            .collect()
    }

    #[test]
    fn method_matches_the_catalog() {
        let root: serde_json::Value =
            serde_json::from_str(include_str!("catalog.json")).unwrap();
        let m = &root["methodology"];
        for (key, value) in [
            ("dictationSeconds", METHOD.dictation),
            ("speedTradeErrorShare", METHOD.speed_trade),
            ("errorOffsetPercent", METHOD.error_offset),
            ("instantWaitSeconds", METHOD.instant),
            ("worstLanguageWeight", METHOD.worst_weight),
            ("streamingErrorDiscount", METHOD.streaming_discount),
            ("overallMaxWaitSeconds", METHOD.overall_wait),
            ("maxLanguageErrorPercent", METHOD.max_error),
            ("fastCpuMaxWaitSeconds", METHOD.cpu_wait),
            ("accurateMaxWaitSeconds", METHOD.accurate_wait),
        ] {
            assert_eq!(m[key].as_f64(), Some(value), "{key}");
        }
    }

    /// Expected values come from running the original package.
    #[test]
    fn picks_match_the_original_package() {
        for (languages, expected) in EXPECTED {
            let got = pick_ids(languages);
            let want: Vec<(String, Role)> =
                expected.iter().map(|(m, r)| (m.to_string(), *r)).collect();
            assert_eq!(got, want, "{languages:?}");
        }
    }

    include!("ranking_expected.rs");

    #[test]
    fn a_model_that_writes_live_is_recommended() {
        let first = |codes: &[&str]| {
            let codes: Vec<String> = codes.iter().map(|c| c.to_string()).collect();
            let found = picks(&codes);
            let mut roles: Vec<_> = found.iter().map(|(_, r)| *r).collect();
            roles.dedup();
            assert_eq!(roles.len(), found.len(), "a role twice: {codes:?}");
            (found[0].0.id.clone(), found[0].1)
        };
        for codes in [&["es"][..], &["es", "en"]] {
            assert_eq!(first(codes).0, "nemotron-3.5-asr-streaming-0.6b");
            assert_eq!(first(codes).1, Role::Recommended);
        }
        // Not one that doesn't hear the language.
        assert_eq!(first(&["ga", "en"]).0, "Fun-ASR-MLT-Nano-2512");
    }

    #[test]
    fn grades_have_thirds() {
        let label = |e| match grade_for_error(e) {
            Grade::Measured { label, .. } => label,
            _ => unreachable!(),
        };
        assert_eq!(
            [label(1.0), label(3.5), label(4.9), label(25.0), label(40.0)],
            ["A+", "A", "A−", "D", "F"]
        );
    }
}
