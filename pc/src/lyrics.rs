use serde::Deserialize;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct LyricLine {
    pub time_ms: i64,
    pub text: String,
    pub trans: String,
}

#[derive(Debug, Clone)]
pub struct ParsedLyrics {
    pub lines: Vec<LyricLine>,
    pub status: String,
    pub duration_ms: i64,
}

#[derive(Debug, Deserialize)]
struct NetEaseSearchResp {
    result: Option<NetEaseSearchResult>,
}

#[derive(Debug, Deserialize)]
struct NetEaseSearchResult {
    songs: Option<Vec<NetEaseSong>>,
}

#[derive(Debug, Deserialize)]
struct NetEaseSong {
    id: u64,
    name: String,
    #[serde(default, alias = "dt")]
    duration: i64,
    #[serde(alias = "ar")]
    artists: Option<Vec<NetEaseArtist>>,
}

#[derive(Debug, Deserialize)]
struct NetEaseArtist {
    name: String,
}

#[derive(Debug, Deserialize)]
struct NetEaseLyricResp {
    lrc: Option<NetEaseLrcBody>,
    tlyric: Option<NetEaseLrcBody>,
}

#[derive(Debug, Deserialize)]
struct NetEaseLrcBody {
    lyric: Option<String>,
}

#[derive(Debug, Deserialize)]
struct QqSearchResp {
    data: Option<QqSearchData>,
}

#[derive(Debug, Deserialize)]
struct QqSearchData {
    song: Option<QqSongList>,
}

#[derive(Debug, Deserialize)]
struct QqSongList {
    list: Option<Vec<QqSong>>,
}

#[derive(Debug, Deserialize)]
struct QqSong {
    #[serde(default)]
    songmid: String,
    #[serde(default)]
    songname: String,
    #[serde(default)]
    interval: i64,
    #[serde(default)]
    singer: Vec<QqSinger>,
}

#[derive(Debug, Deserialize)]
struct QqSinger {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct QqLyricResp {
    #[serde(default)]
    retcode: i32,
    lyric: Option<String>,
    trans: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibItem {
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    duration: Option<f64>,
    synced_lyrics: Option<String>,
}

struct LyricCandidateResult {
    score: i32,
    is_noisy: bool,
    has_trans: bool,
    parsed: ParsedLyrics,
}

fn candidate_rank(c: &LyricCandidateResult) -> (bool, bool, bool, i32) {
    (c.has_trans && !c.is_noisy, !c.is_noisy, c.has_trans, c.score)
}

fn pick_better_candidate(
    a: Option<LyricCandidateResult>,
    b: Option<LyricCandidateResult>,
) -> Option<LyricCandidateResult> {
    match (a, b) {
        (None, None) => None,
        (Some(x), None) | (None, Some(x)) => Some(x),
        (Some(x), Some(y)) => {
            if candidate_rank(&y) > candidate_rank(&x) {
                Some(y)
            } else {
                Some(x)
            }
        }
    }
}

pub struct LyricStore {
    agent: ureq::Agent,
    cache: HashMap<String, ParsedLyrics>,
}

impl LyricStore {
    pub fn new() -> Self {
        let _ = rustls::crypto::CryptoProvider::install_default(rustls_rustcrypto::provider());
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(ureq::tls::RootCerts::WebPki)
            .build();
        #[cfg(target_os = "macos")]
        const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) InkLyrics/0.2.1";
        #[cfg(target_os = "windows")]
        const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) InkLyrics/0.2.1";
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        const USER_AGENT: &str = "InkLyrics/0.2.1";

        let cfg = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(Duration::from_secs(6)))
            .user_agent(USER_AGENT)
            .build();
        Self {
            agent: ureq::Agent::new_with_config(cfg),
            cache: HashMap::new(),
        }
    }

    pub fn get_or_fetch(&mut self, title: &str, artist: &str, dur_ms: i64) -> ParsedLyrics {
        let key = format!("{}|{}", title.trim(), artist.trim());
        if let Some(cached) = self.cache.get(&key) {
            return cached.clone();
        }
        let parsed = self.fetch_best(title, artist, dur_ms);
        self.cache.insert(key, parsed.clone());
        parsed
    }

    fn fetch_best(&self, title: &str, artist: &str, dur_ms: i64) -> ParsedLyrics {
        let clean_title = clean_song_title(title);
        let artists = extract_artists(artist);
        let primary_artist = artists.first().map(|s| s.as_str()).unwrap_or("");
        let query = if primary_artist.is_empty() {
            clean_title.clone()
        } else {
            format!("{} {}", clean_title, primary_artist)
        };

        // 1. NetEase first: strongly prefer clean bilingual (English + Chinese translation)
        let ne_res = self.fetch_netease(&query, &clean_title, &artists, dur_ms);
        if let Some(ref best_ne) = ne_res {
            if best_ne.has_trans && !best_ne.is_noisy {
                return best_ne.parsed.clone();
            }
        }

        // 2. QQ Music (~150-500ms); keep NetEase if NetEase found a clean bilingual match
        let qq_res = self.fetch_qq(&query, &clean_title, &artists, dur_ms);
        let mut best = pick_better_candidate(ne_res, qq_res);

        // 3. LRCLIB fallback if missing or only a noisy remix/cover was matched
        let need_lrclib = best
            .as_ref()
            .map(|b| b.is_noisy || b.score < 50)
            .unwrap_or(true);
        if need_lrclib {
            if let Some(lrc_lib) = self.fetch_lrclib(&clean_title, primary_artist, &artists, dur_ms) {
                best = pick_better_candidate(best, Some(lrc_lib));
            }
        }

        // 4. Title-only NetEase retry for bilingual or missing tracks (e.g. localized artist alias)
        let need_title_retry = best
            .as_ref()
            .map(|b| !b.has_trans || b.is_noisy)
            .unwrap_or(true);
        if need_title_retry && !primary_artist.is_empty() {
            if let Some(ne_t) = self.fetch_netease(&clean_title, &clean_title, &artists, dur_ms) {
                best = pick_better_candidate(best, Some(ne_t));
            }
        }

        if let Some(winner) = best {
            return winner.parsed;
        }

        ParsedLyrics {
            lines: Vec::new(),
            status: "纯音乐 / 暂无同步歌词".to_string(),
            duration_ms: dur_ms.max(0),
        }
    }

    fn fetch_netease(
        &self,
        query: &str,
        clean_title: &str,
        target_artists: &[String],
        target_dur_ms: i64,
    ) -> Option<LyricCandidateResult> {
        let search_url = format!(
            "https://music.163.com/api/search/get/web?s={}&type=1&limit=10",
            url_encode(query)
        );
        let mut resp = self
            .agent
            .get(&search_url)
            .header("Referer", "https://music.163.com/")
            .call()
            .ok()?;
        let sr = resp.body_mut().read_json::<NetEaseSearchResp>().ok()?;
        let songs = sr.result.and_then(|r| r.songs).unwrap_or_default();
        if songs.is_empty() {
            return None;
        }

        let mut scored: Vec<(i32, bool, usize, &NetEaseSong)> = songs
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                let arts: Vec<String> = s
                    .artists
                    .as_ref()
                    .map(|v| v.iter().map(|a| a.name.clone()).collect())
                    .unwrap_or_default();
                let (sc, noisy) = score_candidate(&s.name, &arts, s.duration, clean_title, target_artists, target_dur_ms);
                (sc, noisy, idx, s)
            })
            .filter(|(sc, _, _, _)| *sc >= 20)
            .collect();

        // Non-noisy & highest score first; preserve API popularity order on ties
        scored.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)).then_with(|| a.2.cmp(&b.2)));

        let mut best: Option<LyricCandidateResult> = None;
        for (sc, noisy, _, song) in scored.into_iter().take(6) {
            let lrc_url = format!(
                "https://music.163.com/api/song/lyric?id={}&lv=1&tv=1",
                song.id
            );
            let Ok(mut lresp) = self
                .agent
                .get(&lrc_url)
                .header("Referer", "https://music.163.com/")
                .call()
            else {
                continue;
            };
            let Ok(lr) = lresp.body_mut().read_json::<NetEaseLyricResp>() else {
                continue;
            };
            let raw_lrc = lr.lrc.and_then(|l| l.lyric).unwrap_or_default();
            let raw_tr = lr.tlyric.and_then(|l| l.lyric).unwrap_or_default();
            let lines = parse_lrc(&raw_lrc, &raw_tr);
            if !lines.is_empty() {
                let has_trans = lines.iter().any(|l| !l.trans.is_empty());
                let count = lines.len();
                let dur = if song.duration > 0 { song.duration } else { target_dur_ms.max(0) };
                let cand = LyricCandidateResult {
                    score: sc,
                    is_noisy: noisy,
                    has_trans,
                    parsed: ParsedLyrics {
                        lines,
                        status: format!("网易云歌词 ({} 句)", count),
                        duration_ms: dur,
                    },
                };
                if cand.has_trans && !cand.is_noisy && cand.score >= 85 {
                    return Some(cand);
                }
                best = pick_better_candidate(best, Some(cand));
            }
        }
        best
    }

    fn fetch_qq(
        &self,
        query: &str,
        clean_title: &str,
        target_artists: &[String],
        target_dur_ms: i64,
    ) -> Option<LyricCandidateResult> {
        let search_url = format!(
            "https://c.y.qq.com/soso/fcgi-bin/client_search_cp?p=1&n=8&w={}&format=json",
            url_encode(query)
        );
        let mut resp = self
            .agent
            .get(&search_url)
            .header("Referer", "https://y.qq.com/")
            .call()
            .ok()?;
        let qr = resp.body_mut().read_json::<QqSearchResp>().ok()?;
        let list = qr.data.and_then(|d| d.song).and_then(|s| s.list).unwrap_or_default();
        if list.is_empty() {
            return None;
        }

        let mut scored: Vec<(i32, bool, usize, &QqSong)> = list
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.songmid.is_empty())
            .map(|(idx, s)| {
                let arts: Vec<String> = s.singer.iter().map(|a| a.name.clone()).collect();
                let dur_ms = s.interval.max(0) * 1000;
                let (sc, noisy) = score_candidate(&s.songname, &arts, dur_ms, clean_title, target_artists, target_dur_ms);
                (sc, noisy, idx, s)
            })
            .filter(|(sc, _, _, _)| *sc >= 20)
            .collect();

        scored.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)).then_with(|| a.2.cmp(&b.2)));

        let mut best: Option<LyricCandidateResult> = None;
        for (sc, noisy, _, song) in scored.into_iter().take(4) {
            let lrc_url = format!(
                "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg?songmid={}&format=json&nobase64=1",
                url_encode(&song.songmid)
            );
            let Ok(mut lresp) = self
                .agent
                .get(&lrc_url)
                .header("Referer", "https://y.qq.com/")
                .call()
            else {
                continue;
            };
            let Ok(lr) = lresp.body_mut().read_json::<QqLyricResp>() else {
                continue;
            };
            if lr.retcode != 0 {
                continue;
            }
            let raw_lrc = lr.lyric.unwrap_or_default();
            let raw_tr = lr.trans.unwrap_or_default();
            let lines = parse_lrc(&raw_lrc, &raw_tr);
            if !lines.is_empty() {
                let has_trans = lines.iter().any(|l| !l.trans.is_empty());
                let count = lines.len();
                let dur_ms = if song.interval > 0 {
                    song.interval * 1000
                } else {
                    target_dur_ms.max(0)
                };
                let cand = LyricCandidateResult {
                    score: sc,
                    is_noisy: noisy,
                    has_trans,
                    parsed: ParsedLyrics {
                        lines,
                        status: format!("QQ音乐歌词 ({} 句)", count),
                        duration_ms: dur_ms,
                    },
                };
                if cand.has_trans && !cand.is_noisy {
                    return Some(cand);
                }
                best = pick_better_candidate(best, Some(cand));
            }
        }
        best
    }

    fn fetch_lrclib(
        &self,
        clean_title: &str,
        primary_artist: &str,
        target_artists: &[String],
        target_dur_ms: i64,
    ) -> Option<LyricCandidateResult> {
        let mut urls = Vec::new();
        if !primary_artist.is_empty() {
            urls.push(format!(
                "https://lrclib.net/api/get?track_name={}&artist_name={}",
                url_encode(clean_title),
                url_encode(primary_artist)
            ));
            urls.push(format!(
                "https://lrclib.net/api/search?track_name={}&artist_name={}",
                url_encode(clean_title),
                url_encode(primary_artist)
            ));
        } else {
            urls.push(format!(
                "https://lrclib.net/api/search?q={}",
                url_encode(clean_title)
            ));
        }

        for (i, url) in urls.iter().enumerate() {
            let Ok(mut resp) = self.agent.get(url).call() else {
                continue;
            };
            if i == 0 && !primary_artist.is_empty() {
                if let Ok(item) = resp.body_mut().read_json::<LrcLibItem>() {
                    if let Some(synced) = item.synced_lyrics.as_deref() {
                        let lines = parse_lrc(synced, "");
                        if !lines.is_empty() {
                            let cand_dur = item.duration.map(|d| (d * 1000.0) as i64).unwrap_or(0);
                            let arts = extract_artists(&item.artist_name);
                            let (sc, noisy) = score_candidate(&item.track_name, &arts, cand_dur, clean_title, target_artists, target_dur_ms);
                            if sc >= 20 {
                                let count = lines.len();
                                return Some(LyricCandidateResult {
                                    score: sc,
                                    is_noisy: noisy,
                                    has_trans: false,
                                    parsed: ParsedLyrics {
                                        lines,
                                        status: format!("LRCLIB 歌词 ({} 句)", count),
                                        duration_ms: if cand_dur > 0 { cand_dur } else { target_dur_ms.max(0) },
                                    },
                                });
                            }
                        }
                    }
                }
                continue;
            }

            if let Ok(items) = resp.body_mut().read_json::<Vec<LrcLibItem>>() {
                let mut best: Option<(bool, i32, usize, LrcLibItem, Vec<LyricLine>, i64)> = None;
                for (idx, item) in items.into_iter().enumerate() {
                    let Some(ref synced) = item.synced_lyrics else {
                        continue;
                    };
                    let lines = parse_lrc(synced, "");
                    if lines.is_empty() {
                        continue;
                    }
                    let cand_dur = item.duration.map(|d| (d * 1000.0) as i64).unwrap_or(0);
                    let arts = extract_artists(&item.artist_name);
                    let (sc, noisy) = score_candidate(&item.track_name, &arts, cand_dur, clean_title, target_artists, target_dur_ms);
                    if sc < 20 {
                        continue;
                    }
                    let replace = match &best {
                        None => true,
                        Some((bno, bsc, bidx, _, _, _)) => {
                            (!noisy && *bno) || (noisy == *bno && (sc > *bsc || (sc == *bsc && idx < *bidx)))
                        }
                    };
                    if replace {
                        best = Some((noisy, sc, idx, item, lines, cand_dur));
                    }
                }
                if let Some((noisy, sc, _, _, lines, cand_dur)) = best {
                    let count = lines.len();
                    return Some(LyricCandidateResult {
                        score: sc,
                        is_noisy: noisy,
                        has_trans: false,
                        parsed: ParsedLyrics {
                            lines,
                            status: format!("LRCLIB 歌词 ({} 句)", count),
                            duration_ms: if cand_dur > 0 { cand_dur } else { target_dur_ms.max(0) },
                        },
                    });
                }
            }
        }
        None
    }
}

fn normalize_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for ch in s.trim().chars() {
        let mapped = match ch {
            '’' | '‘' | '`' => '\'',
            '“' | '”' => '"',
            '\u{3000}' | '\t' | '\r' | '\n' => ' ',
            _ => ch,
        };
        if mapped == ' ' {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            for lc in mapped.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        }
    }
    out.trim().to_string()
}

fn strip_trailing_tag(s: &str, open: char, close: char) -> String {
    let mut cur = s.trim().to_string();
    loop {
        if !cur.ends_with(close) {
            break;
        }
        let Some(pos) = cur.rfind(open) else {
            break;
        };
        let inside = cur[pos + 1..cur.len() - 1].to_ascii_lowercase();
        let is_meta = inside.contains("feat")
            || inside.contains("ft.")
            || inside.starts_with("with ")
            || inside.contains("explicit")
            || inside.contains("clean")
            || inside.contains("official")
            || inside.contains("audio")
            || inside.contains("lyric")
            || inside.contains("video")
            || inside.contains("remaster")
            || inside.contains("single")
            || inside.contains("album version")
            || inside.contains("radio edit");
        if is_meta {
            cur = cur[..pos].trim().to_string();
        } else {
            break;
        }
    }
    cur
}

fn clean_song_title(t: &str) -> String {
    let mut s = t.trim().replace('’', "'").replace('‘', "'");
    if let Some(idx) = s.find(" - ") {
        let left = s[..idx].trim();
        let right = s[idx + 3..].to_ascii_lowercase();
        if !left.is_empty()
            && (right.contains("single")
                || right.contains("remaster")
                || right.contains("explicit")
                || right.contains("clean")
                || right.contains("version")
                || right.contains("edit")
                || right.contains("feat")
                || right.contains("live")
                || left.len() >= 3)
        {
            s = left.to_string();
        }
    }
    s = strip_trailing_tag(&s, '(', ')');
    s = strip_trailing_tag(&s, '[', ']');
    s
}

fn strip_all_parens(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth_p = 0i32;
    let mut depth_b = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => depth_p += 1,
            ')' if depth_p > 0 => depth_p -= 1,
            '[' => depth_b += 1,
            ']' if depth_b > 0 => depth_b -= 1,
            _ if depth_p == 0 && depth_b == 0 => out.push(ch),
            _ => {}
        }
    }
    normalize_str(&out)
}

fn extract_artists(artist: &str) -> Vec<String> {
    let norm = artist
        .replace(" feat. ", ",")
        .replace(" Feat. ", ",")
        .replace(" ft. ", ",")
        .replace(" Ft. ", ",")
        .replace(" & ", ",")
        .replace(" / ", ",")
        .replace("、", ",")
        .replace(';', ",")
        .replace('/', ",");
    let mut out = Vec::new();
    for part in norm.split(',') {
        let p = normalize_str(part);
        if !p.is_empty() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

fn score_candidate(
    cand_title: &str,
    cand_artists: &[String],
    cand_dur_ms: i64,
    clean_title: &str,
    target_artists: &[String],
    target_dur_ms: i64,
) -> (i32, bool) {
    let mut score = 0i32;
    let mut is_noisy = false;
    let ct_raw = normalize_str(cand_title);
    let ct = strip_all_parens(cand_title);
    let tt = strip_all_parens(clean_title);

    if ct == tt {
        score += 65;
    } else if !tt.is_empty() && (ct.contains(&tt) || tt.contains(&ct)) {
        score += 30;
    } else {
        let words: Vec<&str> = tt.split_whitespace().filter(|w| w.len() >= 2).collect();
        if !words.is_empty() && words.iter().all(|w| ct.contains(w)) {
            score += 25;
        } else {
            score -= 50;
        }
    }

    if !target_artists.is_empty() {
        let cand_norm: Vec<String> = cand_artists.iter().map(|a| normalize_str(a)).collect();
        let primary = &target_artists[0];
        let mut matched_any = false;
        let mut matched_primary = false;
        for ca in &cand_norm {
            if ca.is_empty() {
                continue;
            }
            if ca == primary || (primary.chars().count() >= 3 && (ca.contains(primary) || primary.contains(ca))) {
                matched_any = true;
                matched_primary = true;
            } else if target_artists
                .iter()
                .any(|ta| ca == ta || (ta.chars().count() >= 3 && (ca.contains(ta) || ta.contains(ca))))
            {
                matched_any = true;
            }
        }
        if matched_primary {
            score += 60;
        } else if matched_any {
            score += 45;
        } else if !tt.is_empty() && cand_norm.iter().any(|ca| ca == &tt || ca.contains(&tt)) {
            // Handle NetEase reuploaders that place the track title inside the artist field
            score -= 15;
        } else {
            score -= 95;
        }
    }

    // Penalize covers, karaoke, instrumentals, remixes unless target itself asks for them
    let tt_raw = normalize_str(clean_title);
    for (kw, pen) in [
        ("karaoke", 60),
        ("instrumental", 60),
        ("伴奏", 60),
        ("原唱", 55),
        ("翻唱", 55),
        ("cover", 50),
        ("remix", 45),
        ("slowed", 45),
        ("reverb", 45),
        ("sped up", 45),
        ("nightcore", 45),
        ("dj", 45),
        ("8d", 45),
        ("live", 25),
    ] {
        if ct_raw.contains(kw) && !tt_raw.contains(kw) {
            score -= pen;
            is_noisy = true;
        }
    }

    if target_dur_ms > 0 && cand_dur_ms > 0 {
        let diff = (cand_dur_ms - target_dur_ms).abs();
        if diff <= 3_000 {
            score += 25;
        } else if diff <= 8_000 {
            score += 12;
        } else if diff > 35_000 {
            score -= 25;
        }
    }

    (score, is_noisy)
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn strip_inline_word_tags(s: &str) -> String {
    if !s.contains('<') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let after = &rest[lt + 1..];
        if let Some(gt) = after.find('>') {
            let inside = &after[..gt];
            if inside.contains(':') && inside.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                rest = &after[gt + 1..];
                continue;
            }
        }
        out.push('<');
        rest = after;
    }
    out.push_str(rest);
    out
}

pub fn parse_lrc(lrc: &str, tr_lrc: &str) -> Vec<LyricLine> {
    let mut main_items = parse_single_lrc(lrc);
    if main_items.is_empty() {
        return Vec::new();
    }
    let tr_items = parse_single_lrc(tr_lrc);
    let mut out = Vec::with_capacity(main_items.len());
    for (ts, text) in main_items.drain(..) {
        let mut trans = String::new();
        if !tr_items.is_empty() {
            if let Some((_, tr_txt)) = tr_items
                .iter()
                .min_by_key(|(tts, _)| (tts - ts).abs())
                .filter(|(tts, _)| (*tts - ts).abs() <= 450)
            {
                if tr_txt != &text {
                    trans = tr_txt.clone();
                }
            }
        }
        out.push(LyricLine {
            time_ms: ts,
            text,
            trans,
        });
    }
    out
}

fn parse_single_lrc(raw: &str) -> Vec<(i64, String)> {
    let mut offset_ms: i64 = 0;
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut rest = line.trim();
        if let Some(off_str) = rest.strip_prefix("[offset:").and_then(|s| s.strip_suffix(']')) {
            if let Ok(v) = off_str.trim().parse::<i64>() {
                offset_ms = v;
            }
            continue;
        }
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some(ms) = parse_timestamp(tag) {
                    timestamps.push((ms - offset_ms).max(0));
                    rest = &rest[end + 1..];
                    continue;
                }
            }
            break;
        }
        let cleaned = decode_entities(&strip_inline_word_tags(rest)).trim().to_string();
        if !timestamps.is_empty() && !cleaned.is_empty() {
            for ts in timestamps {
                out.push((ts, cleaned.clone()));
            }
        }
    }
    out.sort_by_key(|(ts, _)| *ts);
    out
}

fn parse_timestamp(tag: &str) -> Option<i64> {
    let (m_str, s_str) = tag.split_once(':')?;
    let mins: i64 = m_str.trim().parse().ok()?;
    let (sec_str, frac_str) = match s_str.split_once('.') {
        Some((a, b)) => (a, b),
        None => (s_str, "0"),
    };
    let secs: i64 = sec_str.trim().parse().ok()?;
    let frac_clean: String = frac_str.chars().take(3).collect();
    let frac_val: i64 = if frac_clean.is_empty() {
        0
    } else {
        let v: i64 = frac_clean.parse().ok()?;
        match frac_clean.len() {
            1 => v * 100,
            2 => v * 10,
            _ => v,
        }
    };
    Some(mins * 60_000 + secs * 1000 + frac_val)
}

pub struct LyricWindow {
    pub has_lyrics: bool,
    pub line_idx: Option<usize>,
    pub prev_line: String,
    pub prev_time_ms: Option<i64>,
    pub curr_line: String,
    pub curr_trans: String,
    pub next_lines: Vec<String>,
    pub next_time_ms: Option<i64>,
}

pub fn active_window(parsed: &ParsedLyrics, pos_ms: i64) -> LyricWindow {
    if parsed.lines.is_empty() {
        return LyricWindow {
            has_lyrics: false,
            line_idx: None,
            prev_line: String::new(),
            prev_time_ms: None,
            curr_line: parsed.status.clone(),
            curr_trans: String::new(),
            next_lines: Vec::new(),
            next_time_ms: None,
        };
    }
    let mut idx = 0usize;
    for (i, line) in parsed.lines.iter().enumerate() {
        if line.time_ms <= pos_ms {
            idx = i;
        } else {
            break;
        }
    }
    if pos_ms < parsed.lines[0].time_ms {
        let nexts: Vec<String> = parsed.lines.iter().take(4).map(|l| l.text.clone()).collect();
        return LyricWindow {
            has_lyrics: true,
            line_idx: Some(0),
            prev_line: String::new(),
            prev_time_ms: None,
            curr_line: "♪ 前奏中...".to_string(),
            curr_trans: String::new(),
            next_lines: nexts,
            next_time_ms: Some(parsed.lines[0].time_ms),
        };
    }

    let (prev_line, prev_time_ms) = if idx > 0 {
        (parsed.lines[idx - 1].text.clone(), Some(parsed.lines[idx - 1].time_ms))
    } else {
        (String::new(), None)
    };
    let curr_line = parsed.lines[idx].text.clone();
    let curr_trans = parsed.lines[idx].trans.clone();
    let next_lines: Vec<String> = parsed
        .lines
        .iter()
        .skip(idx + 1)
        .take(3)
        .map(|l| l.text.clone())
        .collect();
    let next_time_ms = parsed.lines.get(idx + 1).map(|l| l.time_ms);

    LyricWindow {
        has_lyrics: true,
        line_idx: Some(idx + 1),
        prev_line,
        prev_time_ms,
        curr_line,
        curr_trans,
        next_lines,
        next_time_ms,
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_and_score() {
        assert_eq!(clean_song_title("Rich Baby Daddy (feat. Sexyy Red & SZA)"), "Rich Baby Daddy");
        assert_eq!(clean_song_title("God’s Plan - Single"), "God's Plan");
        let artists = extract_artists("Drake, 21 Savage");
        let (sc_real, noisy_real) = score_candidate("God's Plan (Explicit)", &["Drake".into()], 198_000, "God's Plan", &artists, 198_000);
        let (sc_reup, noisy_reup) = score_candidate("God's Plan", &["God's Plan".into()], 199_000, "God's Plan", &artists, 198_000);
        let (sc_other, _) = score_candidate("God's Plan", &["Lionel Richie".into()], 198_000, "God's Plan", &artists, 198_000);
        let (sc_karaoke, noisy_k) = score_candidate("God's Plan (Karaoke Version)", &["ZZang KARAOKE".into()], 198_000, "God's Plan", &artists, 198_000);
        assert!(sc_real > 100 && !noisy_real);
        assert!(sc_reup >= 50 && !noisy_reup);
        assert!(sc_other < 20);
        assert!(sc_karaoke < 0 && noisy_k);
    }
}
