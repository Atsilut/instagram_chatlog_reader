// SPDX-License-Identifier: AGPL-3.0-or-later

//! Word rankings, phrases, vocabulary diversity, distinctive and shared words, word
//! records, capitalization, word categories and the usage timeline of one word.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;

use rusqlite::Connection;
use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

use super::calendar::{apply_zone, day_of, month_index_of_day};
use super::lexicon::{self, Category, StopWords};
use super::overview::{dense_months, MonthCount};
use super::scan;
use super::text::{self, Case};
use super::{people, ratio, StatsFilter, StatsOptions};
use crate::Result;

const TOP_WORDS: usize = 150;
const PERSON_TOP_WORDS: usize = 50;
const TOP_GRAMS: usize = 50;
/// Longest phrase looked for, in words.
const MAX_GRAM: usize = 6;
/// Shorter phrases are listed as bigrams only.
const MIN_PHRASE_WORDS: usize = 3;
const MIN_GRAM_COUNT: u32 = 2;
const MIN_PHRASE_COUNT: u32 = 3;
const DISTINCTIVE: usize = 25;
const MIN_DISTINCTIVE_COUNT: i64 = 3;
/// The prior of the log-odds ratio is everyone's counts times this.
const PRIOR_WEIGHT: f64 = 0.1;
const SHARED: usize = 50;
const CATEGORY_TERMS: usize = 10;
const RECORDS: usize = 10;
const MIN_REPEATS: u32 = 3;
const MIN_SAMPLE: usize = 50;
const MAX_SAMPLE: usize = 1000;

/// A word or phrase with its count for everyone and for each person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordCount {
    pub word: String,
    pub total: i64,
    pub by_person: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Term {
    pub word: String,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Distinctive {
    pub word: String,
    pub count: i64,
    /// z-score of the log-odds ratio against everyone else; higher is more typical.
    pub score: f64,
}

/// Messages by how they use capital letters; messages without cased letters are left out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capitalization {
    pub lowercase: i64,
    pub capitalized: i64,
    pub all_caps: i64,
    pub mixed: i64,
}

impl Capitalization {
    fn add(&mut self, case: Case) {
        match case {
            Case::Lower => self.lowercase += 1,
            Case::Capitalized => self.capitalized += 1,
            Case::Upper => self.all_caps += 1,
            Case::Mixed => self.mixed += 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonWords {
    pub participant_id: i64,
    pub messages: i64,
    pub words: i64,
    pub unique_words: i64,
    /// Mean share of different words in samples of `sample_size` words, 0..1, or
    /// `None` when this person wrote fewer words than one sample.
    pub diversity: Option<f64>,
    pub top_words: Vec<Term>,
    pub distinctive: Vec<Distinctive>,
    /// Part of this person's different words (stop words aside) that everyone used.
    pub shared_share: f64,
    pub capitalization: Capitalization,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryCount {
    pub category: Category,
    pub total: i64,
    pub by_person: Vec<i64>,
    pub top_terms: Vec<WordCount>,
}

/// A long word and where it was first written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordRecord {
    pub word: String,
    /// In grapheme clusters.
    pub length: u32,
    pub uses: i64,
    pub participant_id: i64,
    pub sort_key: i64,
}

/// A word written many times in one message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepeatRecord {
    pub word: String,
    pub count: u32,
    pub participant_id: i64,
    pub sort_key: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordStats {
    pub total_words: i64,
    pub unique_words: i64,
    /// Words per diversity sample, the same for everyone so longer chats aren't
    /// penalised; `None` when nobody wrote enough.
    pub sample_size: Option<i64>,
    /// One entry per person, in the same order as every `by_person` list.
    pub people: Vec<PersonWords>,
    /// Stop words left out.
    pub top_words: Vec<WordCount>,
    pub bigrams: Vec<WordCount>,
    pub trigrams: Vec<WordCount>,
    /// Repeated phrases of 3 to 6 words, without shorter ones that only occur inside them.
    pub phrases: Vec<WordCount>,
    /// Words everyone used, by the smallest count of any person.
    pub shared: Vec<WordCount>,
    pub shared_words: i64,
    pub categories: Vec<CategoryCount>,
    pub longest_words: Vec<WordRecord>,
    pub most_repeated: Vec<RepeatRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordTimeline {
    /// The query as counted: lowercased, squeezed and without particles.
    pub query: Vec<String>,
    pub total: i64,
    pub by_person: Vec<i64>,
    /// Every month from the first to the last message of the period.
    pub months: Vec<MonthCount>,
}

#[derive(Default)]
struct Interner {
    ids: HashMap<String, u32>,
    words: Vec<String>,
}

impl Interner {
    fn id(&mut self, word: String) -> u32 {
        if let Some(&id) = self.ids.get(&word) {
            return id;
        }
        let id = self.words.len() as u32;
        self.words.push(word.clone());
        self.ids.insert(word, id);
        id
    }

    fn word(&self, id: u32) -> &str {
        &self.words[id as usize]
    }
}

/// Word ids of an n-gram; unused slots hold [`NONE`].
type Gram = [u32; MAX_GRAM];
const NONE: u32 = u32::MAX;

fn gram(ids: &[u32]) -> Gram {
    let mut g = [NONE; MAX_GRAM];
    g[..ids.len()].copy_from_slice(ids);
    g
}

fn gram_ids(g: &Gram) -> &[u32] {
    let len = g.iter().position(|&id| id == NONE).unwrap_or(MAX_GRAM);
    &g[..len]
}

/// Counts of 2- to [`MAX_GRAM`]-word n-grams seen at least [`MIN_GRAM_COUNT`] times,
/// indexed by length - 2. N-grams don't cross messages. A longer n-gram is only
/// counted when both shorter n-grams inside it were frequent, which keeps the maps
/// small on long chats.
fn count_grams(messages: &[(usize, Vec<u32>)]) -> Vec<HashMap<Gram, u32>> {
    let mut out: Vec<HashMap<Gram, u32>> = Vec::new();
    for n in 2..=MAX_GRAM {
        let shorter = out.last();
        let mut counts: HashMap<Gram, u32> = HashMap::new();
        for w in messages.iter().flat_map(|(_, ids)| ids.windows(n)) {
            let frequent = |part: &[u32]| shorter.is_none_or(|s| s.contains_key(&gram(part)));
            if frequent(&w[..n - 1]) && frequent(&w[1..]) {
                *counts.entry(gram(w)).or_default() += 1;
            }
        }
        counts.retain(|_, c| *c >= MIN_GRAM_COUNT);
        out.push(counts);
    }
    out
}

/// N-grams that only occur inside one longer n-gram: their count equals that of an
/// n-gram one word longer that starts or ends with them.
fn subsumed(grams: &[HashMap<Gram, u32>]) -> HashSet<Gram> {
    let mut out = HashSet::new();
    for pair in grams.windows(2) {
        let (shorter, longer) = (&pair[0], &pair[1]);
        for (g, &count) in longer {
            let ids = gram_ids(g);
            for part in [&ids[..ids.len() - 1], &ids[1..]] {
                let part = gram(part);
                if shorter.get(&part) == Some(&count) {
                    out.insert(part);
                }
            }
        }
    }
    out
}

/// Words per diversity sample: the fewest words anyone with at least [`MIN_SAMPLE`]
/// wrote, within [`MIN_SAMPLE`]..[`MAX_SAMPLE`].
fn sample_size(lengths: &[usize]) -> Option<usize> {
    lengths
        .iter()
        .copied()
        .filter(|&l| l >= MIN_SAMPLE)
        .min()
        .map(|l| l.min(MAX_SAMPLE))
}

/// Mean type-token ratio over consecutive `size`-word samples of `words`.
fn diversity(words: &[u32], size: usize) -> Option<f64> {
    let mut seen: HashSet<u32> = HashSet::new();
    let ratios: Vec<f64> = words
        .chunks_exact(size)
        .map(|chunk| {
            seen.clear();
            seen.extend(chunk);
            seen.len() as f64 / size as f64
        })
        .collect();
    (!ratios.is_empty()).then(|| ratios.iter().sum::<f64>() / ratios.len() as f64)
}

/// Keys `mine` uses more than everyone else, by the z-scored log-odds ratio with an
/// informative Dirichlet prior (Monroe, Colaresi and Quinn 2008). `all` holds
/// everyone's counts, `mine` included. Returns key, own count and score.
pub(crate) fn distinctive<K: Clone + Eq + Hash>(
    mine: &HashMap<K, i64>,
    all: &HashMap<K, i64>,
    min_count: i64,
    limit: usize,
    skip: impl Fn(&K) -> bool,
) -> Vec<(K, i64, f64)> {
    let n_mine: i64 = mine.values().sum();
    let n_all: i64 = all.values().sum();
    let n_rest = n_all - n_mine;
    if n_mine == 0 || n_rest == 0 {
        return Vec::new();
    }
    let prior_total = PRIOR_WEIGHT * n_all as f64;
    let mut out: Vec<(K, i64, f64)> = mine
        .iter()
        .filter(|(k, &count)| count >= min_count && !skip(k))
        .filter_map(|(k, &count)| {
            let everyone = all.get(k).copied().unwrap_or(count);
            let prior = PRIOR_WEIGHT * everyone as f64;
            let y_mine = count as f64 + prior;
            let y_rest = (everyone - count) as f64 + prior;
            let rest_mine = n_mine as f64 + prior_total - y_mine;
            let rest_rest = n_rest as f64 + prior_total - y_rest;
            if rest_mine <= 0.0 || rest_rest <= 0.0 {
                return None;
            }
            let delta = (y_mine / rest_mine).ln() - (y_rest / rest_rest).ln();
            let z = delta / (1.0 / y_mine + 1.0 / y_rest).sqrt();
            (z > 0.0).then(|| (k.clone(), count, z))
        })
        .collect();
    out.sort_by(|a, b| b.2.total_cmp(&a.2).then(b.1.cmp(&a.1)));
    out.truncate(limit);
    out
}

/// The `limit` highest counts, ties in key order.
fn top<K: Ord + Clone>(counts: impl IntoIterator<Item = (K, i64)>, limit: usize) -> Vec<(K, i64)> {
    let mut v: Vec<(K, i64)> = counts.into_iter().filter(|(_, c)| *c > 0).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(limit);
    v
}

#[derive(Default)]
struct PersonAcc {
    messages: i64,
    capitalization: Capitalization,
}

pub fn words(conn: &Connection, filter: &StatsFilter, options: &StatsOptions) -> Result<WordStats> {
    let _zone = apply_zone(filter.time_zone.as_deref());
    let people = people(conn, filter)?;
    let n = people.len();
    let index: HashMap<i64, usize> = people.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let mut vocab = Interner::default();
    // Everyone's counts, selected or not, so each person is compared with all the others.
    let mut everyone: HashMap<i64, HashMap<u32, i64>> = HashMap::new();
    let mut each: Vec<PersonAcc> = (0..n).map(|_| PersonAcc::default()).collect();
    // Word ids of the selected people's messages, for phrases and diversity.
    let mut messages: Vec<(usize, Vec<u32>)> = Vec::new();
    let mut first_seen: HashMap<u32, (i64, i64)> = HashMap::new();
    let mut repeats: Vec<(u32, u32, i64, i64)> = Vec::new();
    let stop = StopWords::new(options);

    scan::for_each(conn, filter, scan::Detail::Text, |row, selected| {
        let p = index.get(&row.participant_id).copied().filter(|_| selected);
        if let Some(p) = p {
            each[p].messages += 1;
        }
        let Some(raw) = row.text.as_deref().filter(|_| row.kind.has_text()) else {
            return;
        };
        let clean = text::strip_urls(raw);
        let ids: Vec<u32> = text::tokens(&clean)
            .into_iter()
            .map(|t| vocab.id(t.word))
            .collect();
        let counts = everyone.entry(row.participant_id).or_default();
        for &id in &ids {
            *counts.entry(id).or_default() += 1;
        }
        let Some(p) = p else {
            return;
        };
        if let Some(case) = text::letter_case(&clean) {
            each[p].capitalization.add(case);
        }
        if ids.is_empty() {
            return;
        }
        let mut in_message: HashMap<u32, u32> = HashMap::new();
        for &id in &ids {
            first_seen
                .entry(id)
                .or_insert((row.participant_id, row.sort_key));
            *in_message.entry(id).or_default() += 1;
        }
        if let Some((&id, &count)) = in_message
            .iter()
            .filter(|(&id, &c)| c >= MIN_REPEATS && !stop.contains(vocab.word(id)))
            .max_by_key(|(&id, &c)| (c, std::cmp::Reverse(id)))
        {
            repeats.push((id, count, row.participant_id, row.sort_key));
        }
        messages.push((p, ids));
    })?;

    let is_stop: Vec<bool> = vocab.words.iter().map(|w| stop.contains(w)).collect();
    let empty = HashMap::new();
    let mine: Vec<&HashMap<u32, i64>> = people
        .iter()
        .map(|id| everyone.get(id).unwrap_or(&empty))
        .collect();
    let mut total: HashMap<u32, i64> = HashMap::new();
    for counts in &mine {
        for (&id, &c) in *counts {
            *total.entry(id).or_default() += c;
        }
    }
    let mut all: HashMap<u32, i64> = HashMap::new();
    for counts in everyone.values() {
        for (&id, &c) in counts {
            *all.entry(id).or_default() += c;
        }
    }
    let word_count = |id: u32| WordCount {
        word: vocab.word(id).to_owned(),
        total: total.get(&id).copied().unwrap_or(0),
        by_person: mine
            .iter()
            .map(|m| m.get(&id).copied().unwrap_or(0))
            .collect(),
    };
    // Ranked by word, not id, so ties come out in a stable order.
    let ranked = |counts: &HashMap<u32, i64>, limit: usize| -> Vec<u32> {
        let named = counts
            .iter()
            .filter(|(&id, _)| !is_stop[id as usize])
            .map(|(&id, &c)| ((vocab.word(id), id), c));
        top(named, limit)
            .into_iter()
            .map(|((_, id), _)| id)
            .collect()
    };

    let top_words = ranked(&total, TOP_WORDS)
        .into_iter()
        .map(word_count)
        .collect();

    let shared_ids: Vec<u32> = if n >= 2 {
        let mut ids: Vec<(u32, i64)> = total
            .keys()
            .filter(|&&id| !is_stop[id as usize])
            .filter_map(|&id| {
                let least = mine
                    .iter()
                    .map(|m| m.get(&id).copied().unwrap_or(0))
                    .min()?;
                (least > 0).then_some((id, least))
            })
            .collect();
        ids.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| vocab.word(a.0).cmp(vocab.word(b.0)))
        });
        ids.into_iter().map(|(id, _)| id).collect()
    } else {
        Vec::new()
    };

    let lengths: Vec<usize> = (0..n)
        .map(|p| {
            messages
                .iter()
                .filter(|(q, _)| *q == p)
                .map(|(_, ids)| ids.len())
                .sum()
        })
        .collect();
    let sample = sample_size(&lengths);

    let people_out: Vec<PersonWords> = people
        .iter()
        .enumerate()
        .map(|(p, &participant_id)| {
            let counts = mine[p];
            let diversity = sample.and_then(|size| {
                let words: Vec<u32> = messages
                    .iter()
                    .filter(|(q, _)| *q == p)
                    .flat_map(|(_, ids)| ids.iter().copied())
                    .collect();
                diversity(&words, size)
            });
            let own_words = counts.keys().filter(|&&id| !is_stop[id as usize]).count();
            let shared_own = shared_ids
                .iter()
                .filter(|id| counts.contains_key(id))
                .count();
            PersonWords {
                participant_id,
                messages: each[p].messages,
                words: lengths[p] as i64,
                unique_words: counts.len() as i64,
                diversity,
                top_words: ranked(counts, PERSON_TOP_WORDS)
                    .into_iter()
                    .map(|id| Term {
                        word: vocab.word(id).to_owned(),
                        count: counts[&id],
                    })
                    .collect(),
                distinctive: distinctive(counts, &all, MIN_DISTINCTIVE_COUNT, DISTINCTIVE, |id| {
                    is_stop[*id as usize]
                })
                .into_iter()
                .map(|(id, count, score)| Distinctive {
                    word: vocab.word(id).to_owned(),
                    count,
                    score,
                })
                .collect(),
                shared_share: ratio(shared_own as i64, own_words as i64),
                capitalization: each[p].capitalization,
            }
        })
        .collect();

    let grams = count_grams(&messages);
    let inner = subsumed(&grams);
    let all_stop = |g: &Gram| gram_ids(g).iter().all(|&id| is_stop[id as usize]);
    let gram_text = |g: &Gram| {
        gram_ids(g)
            .iter()
            .map(|&id| vocab.word(id))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let top_grams = |counts: &HashMap<Gram, u32>, min: u32| -> Vec<Gram> {
        let named = counts
            .iter()
            .filter(|(g, &c)| c >= min && !all_stop(g))
            .map(|(g, &c)| ((gram_text(g), *g), c as i64));
        top(named, TOP_GRAMS)
            .into_iter()
            .map(|((_, g), _)| g)
            .collect()
    };
    let bigrams = top_grams(&grams[0], MIN_GRAM_COUNT);
    let trigrams = top_grams(&grams[1], MIN_GRAM_COUNT);
    let phrases: Vec<Gram> = {
        let mut v: Vec<(Gram, u32, String)> = grams
            .iter()
            .flatten()
            .filter(|(g, &c)| {
                c >= MIN_PHRASE_COUNT
                    && gram_ids(g).len() >= MIN_PHRASE_WORDS
                    && !all_stop(g)
                    && !inner.contains(*g)
            })
            .map(|(g, &c)| (*g, c, gram_text(g)))
            .collect();
        v.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then(gram_ids(&b.0).len().cmp(&gram_ids(&a.0).len()))
                .then_with(|| a.2.cmp(&b.2))
        });
        v.into_iter().take(TOP_GRAMS).map(|(g, _, _)| g).collect()
    };
    let mut gram_people: HashMap<Gram, Vec<i64>> = bigrams
        .iter()
        .chain(&trigrams)
        .chain(&phrases)
        .map(|g| (*g, vec![0; n]))
        .collect();
    for (p, ids) in &messages {
        for len in 2..=MAX_GRAM {
            for w in ids.windows(len) {
                if let Some(slot) = gram_people.get_mut(&gram(w)) {
                    slot[*p] += 1;
                }
            }
        }
    }
    let gram_count = |g: &Gram| {
        let by_person = gram_people[g].clone();
        WordCount {
            word: gram_text(g),
            total: by_person.iter().sum(),
            by_person,
        }
    };

    let mut category_people: BTreeMap<Category, Vec<i64>> =
        Category::ALL.iter().map(|&c| (c, vec![0; n])).collect();
    let mut category_terms: BTreeMap<Category, HashMap<u32, i64>> = BTreeMap::new();
    for (p, counts) in mine.iter().enumerate() {
        for (&id, &c) in *counts {
            for category in lexicon::categories(vocab.word(id)) {
                category_people.get_mut(&category).expect("every category")[p] += c;
                *category_terms
                    .entry(category)
                    .or_default()
                    .entry(id)
                    .or_default() += c;
            }
        }
    }
    let categories = category_people
        .into_iter()
        .map(|(category, by_person)| CategoryCount {
            category,
            total: by_person.iter().sum(),
            by_person,
            top_terms: category_terms
                .get(&category)
                .map(|terms| {
                    let named = terms.iter().map(|(&id, &c)| ((vocab.word(id), id), c));
                    top(named, CATEGORY_TERMS)
                        .into_iter()
                        .map(|((_, id), _)| word_count(id))
                        .collect()
                })
                .unwrap_or_default(),
        })
        .collect();

    let mut longest: Vec<(u32, u32)> = total
        .keys()
        .filter(|&&id| {
            vocab
                .word(id)
                .chars()
                .all(|c| c.is_alphabetic() || c == '\'' || c == '-')
        })
        .map(|&id| (id, vocab.word(id).graphemes(true).count() as u32))
        .collect();
    longest.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(total[&b.0].cmp(&total[&a.0]))
            .then_with(|| vocab.word(a.0).cmp(vocab.word(b.0)))
    });
    let longest_words = longest
        .into_iter()
        .take(RECORDS)
        .map(|(id, length)| {
            let (participant_id, sort_key) = first_seen[&id];
            WordRecord {
                word: vocab.word(id).to_owned(),
                length,
                uses: total[&id],
                participant_id,
                sort_key,
            }
        })
        .collect();

    repeats.sort_by(|a, b| b.1.cmp(&a.1).then(a.3.cmp(&b.3)));
    let most_repeated = repeats
        .into_iter()
        .take(RECORDS)
        .map(|(id, count, participant_id, sort_key)| RepeatRecord {
            word: vocab.word(id).to_owned(),
            count,
            participant_id,
            sort_key,
        })
        .collect();

    Ok(WordStats {
        total_words: lengths.iter().sum::<usize>() as i64,
        unique_words: total.len() as i64,
        sample_size: sample.map(|s| s as i64),
        people: people_out,
        top_words,
        bigrams: bigrams.iter().map(gram_count).collect(),
        trigrams: trigrams.iter().map(gram_count).collect(),
        phrases: phrases.iter().map(gram_count).collect(),
        shared_words: shared_ids.len() as i64,
        shared: shared_ids
            .into_iter()
            .take(SHARED)
            .map(word_count)
            .collect(),
        categories,
        longest_words,
        most_repeated,
    })
}

/// The counted words of a word or phrase query, at most [`MAX_GRAM`] of them.
pub(crate) fn query_words(query: &str) -> Vec<String> {
    text::tokens(query)
        .into_iter()
        .take(MAX_GRAM)
        .map(|t| t.word)
        .collect()
}

/// How often `words` appear as consecutive counted words of `clean` (text without URLs).
pub(crate) fn occurrences(clean: &str, words: &[String]) -> usize {
    if words.is_empty() {
        return 0;
    }
    let message: Vec<String> = text::tokens(clean).into_iter().map(|t| t.word).collect();
    message.windows(words.len()).filter(|w| *w == words).count()
}

/// How often the selected people wrote `query` each month. A query of several words is
/// matched as consecutive words of one message.
pub fn word_timeline(conn: &Connection, filter: &StatsFilter, query: &str) -> Result<WordTimeline> {
    let _zone = apply_zone(filter.time_zone.as_deref());
    let people = people(conn, filter)?;
    let n = people.len();
    let index: HashMap<i64, usize> = people.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let words = query_words(query);
    let mut months: BTreeMap<i32, Vec<i64>> = BTreeMap::new();

    scan::for_each(conn, filter, scan::Detail::Text, |row, selected| {
        let Some(&p) = index.get(&row.participant_id).filter(|_| selected) else {
            return;
        };
        let slot = months
            .entry(month_index_of_day(day_of(row.ts_minute)))
            .or_insert_with(|| vec![0; n]);
        let Some(raw) = row.text.as_deref().filter(|_| row.kind.has_text()) else {
            return;
        };
        slot[p] += occurrences(&text::strip_urls(raw), &words) as i64;
    })?;

    let months = dense_months(months, n);
    let by_person: Vec<i64> = (0..n)
        .map(|p| months.iter().map(|m| m.by_person[p]).sum())
        .collect();
    Ok(WordTimeline {
        query: words,
        total: by_person.iter().sum(),
        by_person,
        months,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(pairs: &[(&'static str, i64)]) -> HashMap<&'static str, i64> {
        pairs.iter().copied().collect()
    }

    #[test]
    fn log_odds_favours_what_one_person_says_more() {
        let mine = counts(&[("pizza", 20), ("hello", 10)]);
        let all = counts(&[("pizza", 21), ("hello", 30), ("tacos", 20)]);
        let found = distinctive(&mine, &all, 3, 10, |_| false);
        let words: Vec<&str> = found.iter().map(|f| f.0).collect();
        // "hello" is used less than by the others relative to their volume.
        assert_eq!(words, vec!["pizza"]);
        assert!(found[0].2 > 0.0);
        let rest = counts(&[("hello", 20), ("tacos", 20), ("pizza", 1)]);
        let theirs = distinctive(&rest, &all, 3, 10, |_| false);
        assert_eq!(
            theirs.iter().map(|f| f.0).collect::<Vec<_>>(),
            vec!["tacos", "hello"]
        );
        assert!(distinctive(&mine, &mine, 1, 10, |_| false).is_empty());
    }

    #[test]
    fn diversity_uses_equal_samples() {
        assert_eq!(sample_size(&[10, 120, 80]), Some(80));
        assert_eq!(sample_size(&[10, 20]), None);
        assert_eq!(sample_size(&[5000, 4000]), Some(MAX_SAMPLE));
        // Ten different words, written twice by one person and five times by another:
        // with samples of 10 words both use every word once per sample.
        let words: Vec<u32> = (0..10).collect();
        let twice: Vec<u32> = words.iter().cycle().take(20).copied().collect();
        let five: Vec<u32> = words.iter().cycle().take(50).copied().collect();
        assert_eq!(diversity(&twice, 10), Some(1.0));
        assert_eq!(diversity(&five, 10), Some(1.0));
        assert_eq!(diversity(&[1, 1, 2, 2], 4), Some(0.5));
        assert_eq!(diversity(&[1, 2], 4), None);
    }

    #[test]
    fn phrases_inside_a_longer_phrase_are_dropped() {
        let message = |ids: &[u32]| (0, ids.to_vec());
        // "1 2 3" three times, and "1 2" once more on its own.
        let messages = vec![
            message(&[1, 2, 3]),
            message(&[1, 2, 3]),
            message(&[1, 2, 3, 9]),
            message(&[1, 2]),
        ];
        let grams = count_grams(&messages);
        assert_eq!(grams[0][&gram(&[1, 2])], 4);
        assert_eq!(grams[1][&gram(&[1, 2, 3])], 3);
        // "2 3 9" was seen once, and "1 2 3 9" only once, so neither is kept.
        assert!(!grams[1].contains_key(&gram(&[2, 3, 9])));
        let inner = subsumed(&grams);
        assert!(inner.contains(&gram(&[2, 3])));
        assert!(!inner.contains(&gram(&[1, 2])));
    }
}
