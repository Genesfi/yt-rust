//! Embedded QuickJS solver for YouTube stream `n` and `signatureCipher` challenges.
//!
//! Uses yt-dlp's EJS solver (`assets/ejs/yt.solver.{lib,core}.min.js`) compiled to
//! cached QuickJS bytecode so bot-checked / signed-in `WEB` InnerTube streams resolve
//! in-process within a few milliseconds without spawning `yt-dlp`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crossbeam_channel::{RecvTimeoutError, Sender};
use rquickjs::{Context, Runtime, qjs};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::oneshot;

pub use crate::botguard::replace_pot_in_url;
pub use crate::tv_challenge::{
    BUNDLED_EJS_CORE as CORE, BUNDLED_EJS_LIB as LIB, apply_solved_streaming_challenges,
    collect_streaming_challenges, extract_manifest_n, player_id, replace_manifest_n,
    signature_timestamp,
};
const BUNDLED_EJS_VERSION: &str = "0.9.0";
const EJS_REPO: &str = "yt-dlp/ejs";
const IDLE: Duration = Duration::from_secs(60);
const PLAYER_TTL: Duration = Duration::from_secs(3600);
const JS_LIMIT: Duration = Duration::from_secs(45);

fn solver_tag_for(lib: &str, core: &str) -> String {
    let mut h = Sha256::new();
    h.update(lib.as_bytes());
    h.update(b"\0");
    h.update(core.as_bytes());
    let digest = h.finalize();
    format!(
        "{:02x}{:02x}{:02x}{:02x}",
        digest[0], digest[1], digest[2], digest[3]
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayerVariant {
    Tcl,
    Tv,
}

impl PlayerVariant {
    fn tag(self) -> &'static str {
        match self {
            Self::Tcl => "tcl",
            Self::Tv => "tv",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Player {
    pub id: String,
    pub cache_key: String,
    pub sts: u32,
}

type Reply<T> = oneshot::Sender<anyhow::Result<T>>;

enum Job {
    Preprocess {
        base: String,
        lib: String,
        core: String,
        reply: Reply<String>,
    },
    SolveBatch {
        path: PathBuf,
        ns: Vec<String>,
        sigs: Vec<String>,
        reply: Reply<(HashMap<String, String>, HashMap<String, String>)>,
    },
}

pub struct Solver {
    dir: PathBuf,
    worker: Mutex<Option<Sender<Job>>>,
    players: tokio::sync::Mutex<HashMap<PlayerVariant, (Player, Instant)>>,
    prepare_lock: tokio::sync::Mutex<()>,
    failed: Mutex<HashMap<PlayerVariant, Instant>>,
    auto_updated: std::sync::atomic::AtomicBool,
}

impl Solver {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join("ejs"),
            worker: Mutex::new(None),
            players: tokio::sync::Mutex::new(HashMap::new()),
            prepare_lock: tokio::sync::Mutex::new(()),
            failed: Mutex::new(HashMap::new()),
            auto_updated: std::sync::atomic::AtomicBool::new(false),
        }
    }

    fn load_solver_scripts(&self) -> (String, String) {
        let solver_dir = self.dir.join("solver");
        if let (Ok(lib), Ok(core)) = (
            std::fs::read_to_string(solver_dir.join("yt.solver.lib.min.js")),
            std::fs::read_to_string(solver_dir.join("yt.solver.core.min.js")),
        ) {
            if !lib.is_empty() && !core.is_empty() {
                return (lib, core);
            }
        }
        (LIB.to_owned(), CORE.to_owned())
    }

    /// Returns a human-readable label for the active EJS solver version (for Settings).
    pub fn active_version_label(data_dir: &Path) -> String {
        let vpath = data_dir.join("ejs").join("solver").join("version.txt");
        if let Ok(v) = std::fs::read_to_string(vpath) {
            let v = v.trim();
            if !v.is_empty() {
                return format!("v{v} (updated)");
            }
        }
        format!("v{BUNDLED_EJS_VERSION} (bundled)")
    }

    /// Downloads the latest `yt-dlp/ejs` solver bundle, validates it inside QuickJS,
    /// stores it under `{data_dir}/ejs/solver/`, and invalidates cached player scripts.
    pub async fn update_solver(&self, http: &reqwest::Client) -> anyhow::Result<String> {
        let release: Value = http
            .get(format!("https://api.github.com/repos/{EJS_REPO}/releases/latest"))
            .header("User-Agent", "yt-rust")
            .timeout(Duration::from_secs(15))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let tag = release["tag_name"]
            .as_str()
            .unwrap_or("latest")
            .trim_start_matches('v')
            .to_owned();
        let assets = release["assets"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("yt-dlp/ejs release has no assets"))?;

        let mut fetched = HashMap::new();
        for name in ["yt.solver.lib.min.js", "yt.solver.core.min.js"] {
            let asset = assets
                .iter()
                .find(|a| a["name"].as_str() == Some(name))
                .ok_or_else(|| anyhow::anyhow!("Missing {name} in {EJS_REPO} release {tag}"))?;
            let url = asset["browser_download_url"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("Missing download URL for {name}"))?;
            let expected_sha = asset["digest"]
                .as_str()
                .and_then(|d| d.strip_prefix("sha256:"))
                .map(str::to_ascii_lowercase);
            let bytes = http
                .get(url)
                .header("User-Agent", "yt-rust")
                .timeout(Duration::from_secs(30))
                .send()
                .await?
                .error_for_status()?
                .bytes()
                .await?;
            if let Some(want) = expected_sha {
                let got = format!("{:x}", Sha256::digest(&bytes));
                anyhow::ensure!(got == want, "{name} SHA-256 mismatch: {got} != {want}");
            }
            let text = String::from_utf8(bytes.to_vec())
                .map_err(|_| anyhow::anyhow!("{name} is not valid UTF-8"))?;
            fetched.insert(name, text);
        }

        let lib = fetched.remove("yt.solver.lib.min.js").unwrap();
        let core = fetched.remove("yt.solver.core.min.js").unwrap();
        let lib_chk = lib.clone();
        let core_chk = core.clone();
        tokio::task::spawn_blocking(move || validate_solver_bundle(&lib_chk, &core_chk))
            .await??;

        let solver_dir = self.dir.join("solver");
        std::fs::create_dir_all(&solver_dir)?;
        let lib_tmp = solver_dir.join("yt.solver.lib.min.js.part");
        let core_tmp = solver_dir.join("yt.solver.core.min.js.part");
        std::fs::write(&lib_tmp, &lib)?;
        std::fs::write(&core_tmp, &core)?;
        std::fs::rename(&lib_tmp, solver_dir.join("yt.solver.lib.min.js"))?;
        std::fs::rename(&core_tmp, solver_dir.join("yt.solver.core.min.js"))?;
        let _ = std::fs::write(solver_dir.join("version.txt"), &tag);

        self.players.lock().await.clear();
        self.failed.lock().unwrap().clear();
        log::info!(
            "jsc: updated EJS solver to v{tag} (tag={})",
            solver_tag_for(&lib, &core)
        );
        Ok(tag)
    }

    pub async fn player(&self, http: &reqwest::Client) -> anyhow::Result<Player> {
        self.player_variant(http, PlayerVariant::Tcl).await
    }

    pub async fn player_tv(&self, http: &reqwest::Client) -> anyhow::Result<Player> {
        self.player_variant(http, PlayerVariant::Tv).await
    }

    async fn player_variant(
        &self,
        http: &reqwest::Client,
        variant: PlayerVariant,
    ) -> anyhow::Result<Player> {
        if let Some((p, _)) = self
            .players
            .lock()
            .await
            .get(&variant)
            .filter(|(_, at)| at.elapsed() < PLAYER_TTL)
        {
            return Ok(p.clone());
        }
        let _prep = self.prepare_lock.lock().await;
        if let Some((p, _)) = self
            .players
            .lock()
            .await
            .get(&variant)
            .filter(|(_, at)| at.elapsed() < PLAYER_TTL)
        {
            return Ok(p.clone());
        }
        if self
            .failed
            .lock()
            .unwrap()
            .get(&variant)
            .is_some_and(|at| at.elapsed() < Duration::from_secs(300))
        {
            anyhow::bail!("player solver preparation ({}) failed recently", variant.tag());
        }
        let res = self.prepare_variant(http, variant).await;
        match &res {
            Ok(p) => {
                self.players
                    .lock()
                    .await
                    .insert(variant, (p.clone(), Instant::now()));
            }
            Err(e) => {
                log::warn!("jsc: player solver preparation ({}) failed: {e:#}", variant.tag());
                self.failed.lock().unwrap().insert(variant, Instant::now());
            }
        }
        res
    }

    #[allow(dead_code)]
    async fn prepare(&self, http: &reqwest::Client) -> anyhow::Result<Player> {
        self.prepare_variant(http, PlayerVariant::Tcl).await
    }

    async fn prepare_variant(
        &self,
        http: &reqwest::Client,
        variant: PlayerVariant,
    ) -> anyhow::Result<Player> {
        let iframe = http
            .get("https://www.youtube.com/iframe_api")
            .timeout(Duration::from_secs(8))
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        let id = player_id(&iframe)
            .ok_or_else(|| anyhow::anyhow!("no player version in iframe_api"))?;
        let (mut lib, mut core) = self.load_solver_scripts();
        let mut tag = solver_tag_for(&lib, &core);
        let vtag = variant.tag();
        let mut cache_key = format!("{id}_{vtag}_{tag}");
        let mut script = self.dir.join(format!("{cache_key}.js"));
        let sts = match std::fs::read_to_string(self.dir.join(format!("{cache_key}.sts")))
            .ok()
            .and_then(|s| s.trim().parse().ok())
        {
            Some(sts) if script.exists() => sts,
            _ => {
                let t = Instant::now();
                // YouTube's TVHTML5 client uses `tv-player-ias.js` (5-digit STS), while WEB and
                // WEB_SAFARI require the 8-digit STS `tcl` variant (`FORCE_STS_V8` in yt-dlp).
                let tv_url = format!(
                    "https://www.youtube.com/s/player/{id}/tv-player-ias.vflset/tv-player-ias.js"
                );
                let tcl_url = format!(
                    "https://www.youtube.com/s/player/{id}/player_es6_tcl.vflset/en_US/base.js"
                );
                let ias_url = format!(
                    "https://www.youtube.com/s/player/{id}/player_ias.vflset/en_US/base.js"
                );
                let urls: &[&str] = match variant {
                    PlayerVariant::Tv => &[&tv_url, &tcl_url, &ias_url],
                    PlayerVariant::Tcl => &[&tcl_url, &ias_url],
                };
                let mut base_opt = None;
                let mut last_fetch_err = None;
                for (i, url) in urls.iter().enumerate() {
                    match http
                        .get(*url)
                        .timeout(Duration::from_secs(15))
                        .send()
                        .await
                        .and_then(|r| r.error_for_status())
                    {
                        Ok(resp) => {
                            base_opt = Some(resp.text().await?);
                            break;
                        }
                        Err(e) => {
                            if i + 1 < urls.len() {
                                log::warn!(
                                    "jsc: {vtag} player fetch failed ({e}); trying fallback variant"
                                );
                            }
                            last_fetch_err = Some(e);
                        }
                    }
                }
                let base = match base_opt {
                    Some(b) => b,
                    None => return Err(last_fetch_err.unwrap().into()),
                };
                let sts = signature_timestamp(&base)
                    .ok_or_else(|| anyhow::anyhow!("no signatureTimestamp in player {id}"))?;
                let (reply, rx) = oneshot::channel();
                self.send(Job::Preprocess {
                    base: base.clone(),
                    lib,
                    core,
                    reply,
                })?;
                let pre = match rx.await? {
                    Ok(pre) => pre,
                    Err(first_err)
                        if !self
                            .auto_updated
                            .swap(true, std::sync::atomic::Ordering::Relaxed) =>
                    {
                        log::warn!(
                            "jsc: preprocess failed ({first_err:#}); checking for newer yt-dlp/ejs solver"
                        );
                        if self.update_solver(http).await.is_ok() {
                            let (new_lib, new_core) = self.load_solver_scripts();
                            tag = solver_tag_for(&new_lib, &new_core);
                            cache_key = format!("{id}_{vtag}_{tag}");
                            script = self.dir.join(format!("{cache_key}.js"));
                            lib = new_lib;
                            core = new_core;
                            let (reply2, rx2) = oneshot::channel();
                            self.send(Job::Preprocess {
                                base,
                                lib,
                                core,
                                reply: reply2,
                            })?;
                            rx2.await??
                        } else {
                            return Err(first_err);
                        }
                    }
                    Err(err) => return Err(err),
                };
                // Keep sibling variant caches for the same `(id, tag)` (e.g. `tcl` + `tv`) and
                // every player still held in memory: YouTube may serve different player ids
                // to consecutive requests, and deleting a live script breaks later solves.
                let mut keep = vec![format!("{id}_tcl_{tag}"), format!("{id}_tv_{tag}")];
                keep.extend(
                    self.players
                        .lock()
                        .await
                        .values()
                        .map(|(p, _)| p.cache_key.clone()),
                );
                prune_player_cache(&self.dir, &keep);
                std::fs::create_dir_all(&self.dir)?;
                std::fs::write(&script, pre)?;
                std::fs::write(self.dir.join(format!("{cache_key}.sts")), sts.to_string())?;
                log::info!(
                    "jsc: preprocessed YouTube player {id} ({vtag}, sts={sts}, tag={tag}) in {:?}",
                    t.elapsed()
                );
                sts
            }
        };
        Ok(Player { id, cache_key, sts })
    }

    pub async fn warm(&self, http: &reqwest::Client) -> anyhow::Result<()> {
        let player = self.player(http).await?;
        let _ = self.solve_batch(&player, Vec::new(), Vec::new()).await?;
        Ok(())
    }

    pub async fn solve_batch(
        &self,
        player: &Player,
        ns: Vec<String>,
        sigs: Vec<String>,
    ) -> anyhow::Result<(HashMap<String, String>, HashMap<String, String>)> {
        let path = self.dir.join(format!("{}.js", player.cache_key));
        let (reply, rx) = oneshot::channel();
        self.send(Job::SolveBatch {
            path: path.clone(),
            ns: ns.clone(),
            sigs: sigs.clone(),
            reply,
        })?;
        match rx.await {
            Ok(res) => res,
            Err(_) => {
                let (reply, rx) = oneshot::channel();
                self.send(Job::SolveBatch {
                    path,
                    ns,
                    sigs,
                    reply,
                })?;
                rx.await?
            }
        }
    }

    /// Resolves `n`, `signatureCipher`, and optional `&pot=` onto every entry in
    /// `streamingData.adaptiveFormats` and `streamingData.formats` in place.
    pub async fn solve_streaming_data(
        &self,
        player: &Player,
        streaming_data: &mut Value,
        pot_stream: Option<&str>,
    ) -> anyhow::Result<()> {
        let ch = collect_streaming_challenges(streaming_data);
        if ch.entries.is_empty() && ch.hls_raw.is_none() {
            return Ok(());
        }

        let (n_map, sig_map) = if ch.ns.is_empty() && ch.sigs.is_empty() {
            (HashMap::new(), HashMap::new())
        } else {
            let n_req = ch.ns.len();
            let sig_req = ch.sigs.len();
            let (nm, sm) = self
                .solve_batch(player, ch.ns.clone(), ch.sigs.clone())
                .await?;
            if nm.len() < n_req || sm.len() < sig_req {
                log::warn!(
                    "jsc: partial solve for player {}: n={}/{}, sig={}/{}",
                    player.id,
                    nm.len(),
                    n_req,
                    sm.len(),
                    sig_req
                );
            }
            (nm, sm)
        };

        apply_solved_streaming_challenges(streaming_data, ch, &n_map, &sig_map, pot_stream);
        Ok(())
    }

    fn send(&self, mut job: Job) -> anyhow::Result<()> {
        let mut worker = self.worker.lock().unwrap();
        if let Some(tx) = worker.as_ref() {
            match tx.send(job) {
                Ok(()) => return Ok(()),
                Err(e) => job = e.0,
            }
        }
        let (tx, rx) = crossbeam_channel::unbounded();
        std::thread::Builder::new()
            .name("jsc-solver".into())
            .spawn(move || {
                let mut loaded: Option<(PathBuf, Runtime, Context)> = None;
                loop {
                    match rx.recv_timeout(IDLE) {
                        Ok(Job::Preprocess {
                            base,
                            lib,
                            core,
                            reply,
                        }) => {
                            // Drop any resident solver Runtime before allocating the heavy AST
                            // preprocess Runtime so two VMs never coexist in RAM.
                            loaded = None;
                            let res = preprocess(&base, &lib, &core);
                            drop(base);
                            drop(lib);
                            drop(core);
                            crate::trim_process_memory();
                            let _ = reply.send(res);
                        }
                        Ok(Job::SolveBatch {
                            path,
                            ns,
                            sigs,
                            reply,
                        }) => {
                            if loaded.as_ref().is_none_or(|(p, ..)| *p != path) {
                                loaded = None;
                                match load(&path) {
                                    Ok((rt, ctx)) => loaded = Some((path, rt, ctx)),
                                    Err(e) => {
                                        let _ = reply.send(Err(e));
                                        continue;
                                    }
                                }
                            }
                            let (_, rt, ctx) = loaded.as_ref().unwrap();
                            watchdog(rt);
                            let res = solve_batch_ctx(ctx, &ns, &sigs);
                            rt.run_gc();
                            let _ = reply.send(res);
                        }
                        Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                            if loaded.take().is_some() {
                                crate::trim_process_memory();
                            }
                            return;
                        }
                    }
                }
            })?;
        tx.send(job)
            .map_err(|_| anyhow::anyhow!("jsc solver thread failed to start"))?;
        *worker = Some(tx);
        Ok(())
    }
}

/// Removes cached player files whose cache key is not listed in `keep`.
fn prune_player_cache(dir: &Path, keep: &[String]) {
    let Ok(files) = std::fs::read_dir(dir) else {
        return;
    };
    for f in files.flatten() {
        let path = f.path();
        let name = f.file_name();
        let name = name.to_string_lossy();
        let kept = keep
            .iter()
            .any(|k| name.strip_prefix(k.as_str()).is_some_and(|r| r.starts_with('.')));
        if path.is_file() && !kept {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn js_err(ctx: &rquickjs::Ctx, e: rquickjs::Error) -> anyhow::Error {
    if matches!(e, rquickjs::Error::Exception) {
        let ex = ctx.catch();
        let msg = ex
            .as_exception()
            .map(|x| x.to_string())
            .or_else(|| ex.as_string().and_then(|s| s.to_string().ok()));
        anyhow::anyhow!("js: {}", msg.unwrap_or_else(|| "exception".into()))
    } else {
        anyhow::anyhow!("js: {e}")
    }
}

fn watchdog(rt: &Runtime) {
    let deadline = Instant::now() + JS_LIMIT;
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
}

fn ejs_bootstrap_prefix(lib: &str, core: &str) -> String {
    format!(
        "if (typeof globalThis.structuredClone !== \"function\") {{\n\
           globalThis.structuredClone = function _sc(v) {{\n\
             if (v === null || typeof v !== \"object\") return v;\n\
             if (v instanceof RegExp) return new RegExp(v.source, v.flags);\n\
             if (v instanceof Date) return new Date(v.getTime());\n\
             if (Array.isArray(v)) return v.map(_sc);\n\
             if (v instanceof Map) {{ var m = new Map(); v.forEach(function(val, k) {{ m.set(_sc(k), _sc(val)); }}); return m; }}\n\
             if (v instanceof Set) {{ var s = new Set(); v.forEach(function(val) {{ s.add(_sc(val)); }}); return s; }}\n\
             var o = {{}};\n\
             for (var k in v) {{ if (Object.prototype.hasOwnProperty.call(v, k)) o[k] = _sc(v[k]); }}\n\
             return o;\n\
           }};\n\
         }}\n\
         {lib}\n\
         var _ejsLib = (typeof lib === \"object\" && lib && lib.lib) ? lib.lib : lib;\n\
         Object.assign(globalThis, _ejsLib);\n\
         globalThis.require = function(name) {{\n\
           if (_ejsLib && _ejsLib[name]) return _ejsLib[name];\n\
           throw new Error(\"Dynamic require of \" + name + \" is not supported\");\n\
         }};\n\
         {core}\n\
         var _jscFn = (typeof jsc === \"function\") ? jsc : (jsc && jsc.default);\n"
    )
}

fn validate_solver_bundle(lib: &str, core: &str) -> anyhow::Result<()> {
    let rt = Runtime::new()?;
    rt.set_max_stack_size(64 << 20);
    watchdog(&rt);
    let ctx = Context::full(&rt)?;
    ctx.with(|ctx| {
        let src = format!(
            "{}\n\
             (typeof _ejsLib.meriyah.parse === \"function\")\n\
             && (typeof _ejsLib.astring.generate === \"function\")\n\
             && (typeof _jscFn === \"function\")",
            ejs_bootstrap_prefix(lib, core)
        );
        let ok: bool = ctx.eval(src).map_err(|e| js_err(&ctx, e))?;
        anyhow::ensure!(ok, "downloaded EJS solver bundle missing meriyah/astring/jsc");
        Ok(())
    })
}

fn preprocess(base: &str, lib: &str, core: &str) -> anyhow::Result<String> {
    let rt = Runtime::new()?;
    rt.set_memory_limit(384 << 20);
    rt.set_max_stack_size(64 << 20);
    watchdog(&rt);
    let ctx = Context::full(&rt)?;
    ctx.with(|ctx| {
        // Bind `base.js` directly into JS globals instead of JSON-escaping and embedding a ~3 MB
        // string literal inside the eval source, avoiding multiple simultaneous multi-MB copies.
        ctx.globals()
            .set("__yt_base", base)
            .map_err(|e| js_err(&ctx, e))?;
        let src = format!(
            "{}\n\
             if (typeof _jscFn !== \"function\") throw new Error(\"ejs solver export missing\");\n\
             JSON.stringify(_jscFn({{type: \"player\", player: __yt_base, output_preprocessed: true, requests: []}}))",
            ejs_bootstrap_prefix(lib, core)
        );
        let out: String = ctx.eval(src).map_err(|e| js_err(&ctx, e))?;
        let v: Value = serde_json::from_str(&out)?;
        v["preprocessed_player"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| anyhow::anyhow!("solver returned no player: {out:.200}"))
    })
}

fn load(path: &Path) -> anyhow::Result<(Runtime, Context)> {
    let t = Instant::now();
    let cached = path.with_extension("qbc");
    if let Ok(bc) = std::fs::read(&cached) {
        let rt = Runtime::new()?;
        rt.set_memory_limit(128 << 20);
        rt.set_max_stack_size(64 << 20);
        watchdog(&rt);
        let ctx = Context::full(&rt)?;
        match ctx.with(|ctx| run_bytecode(&ctx, &bc)) {
            Ok(()) => {
                rt.run_gc();
                log::debug!("jsc: loaded solver in {:?}", t.elapsed());
                return Ok((rt, ctx));
            }
            Err(e) => {
                log::info!("jsc: cached bytecode unusable ({e:#}); recompiling");
                // Drop failed Runtime/Context before spawning the compiler Runtime.
                drop(ctx);
                drop(rt);
            }
        }
    }

    let bc = {
        let source = std::fs::read_to_string(path)?;
        compile(&source)?
    };
    let _ = std::fs::write(&cached, &bc);
    crate::trim_process_memory();

    let rt = Runtime::new()?;
    rt.set_memory_limit(128 << 20);
    rt.set_max_stack_size(64 << 20);
    watchdog(&rt);
    let ctx = Context::full(&rt)?;
    ctx.with(|ctx| run_bytecode(&ctx, &bc))?;
    rt.run_gc();
    log::debug!("jsc: loaded solver in {:?}", t.elapsed());
    Ok((rt, ctx))
}

fn compile(pre: &str) -> anyhow::Result<Vec<u8>> {
    let rt = Runtime::new()?;
    rt.set_memory_limit(256 << 20);
    rt.set_max_stack_size(64 << 20);
    watchdog(&rt);
    let ctx = Context::full(&rt)?;
    let src = format!(
        "var _r = {{n: null, sig: null}};\n(function (_result) {{\n{pre}\n}})(_r);\n\0"
    );
    ctx.with(|ctx| unsafe {
        let c = ctx.as_raw().as_ptr();
        let flags = (qjs::JS_EVAL_TYPE_GLOBAL | qjs::JS_EVAL_FLAG_COMPILE_ONLY) as i32;
        let f = qjs::JS_Eval(
            c,
            src.as_ptr().cast(),
            (src.len() - 1) as _,
            c"solver.js".as_ptr(),
            flags,
        );
        if qjs::JS_IsException(f) {
            return Err(js_err(&ctx, rquickjs::Error::Exception));
        }
        let mut len = 0;
        let flags = (qjs::JS_WRITE_OBJ_BYTECODE
            | qjs::JS_WRITE_OBJ_STRIP_SOURCE
            | qjs::JS_WRITE_OBJ_STRIP_DEBUG) as i32;
        let buf = qjs::JS_WriteObject(c, &mut len, f, flags);
        qjs::JS_FreeValue(c, f);
        anyhow::ensure!(!buf.is_null(), "js: couldn't write bytecode");
        let out = std::slice::from_raw_parts(buf, len as usize).to_vec();
        qjs::js_free(c, buf.cast());
        Ok(out)
    })
}

fn run_bytecode(ctx: &rquickjs::Ctx, bc: &[u8]) -> anyhow::Result<()> {
    unsafe {
        let c = ctx.as_raw().as_ptr();
        let f = qjs::JS_ReadObject(
            c,
            bc.as_ptr(),
            bc.len() as _,
            qjs::JS_READ_OBJ_BYTECODE as i32,
        );
        if qjs::JS_IsException(f) {
            return Err(js_err(ctx, rquickjs::Error::Exception));
        }
        let r = qjs::JS_EvalFunction(c, f);
        if qjs::JS_IsException(r) {
            return Err(js_err(ctx, rquickjs::Error::Exception));
        }
        qjs::JS_FreeValue(c, r);
    }
    Ok(())
}

fn solve_batch_ctx(
    ctx: &Context,
    ns: &[String],
    sigs: &[String],
) -> anyhow::Result<(HashMap<String, String>, HashMap<String, String>)> {
    ctx.with(|ctx| {
        let mut n_out = HashMap::with_capacity(ns.len());
        let mut sig_out = HashMap::with_capacity(sigs.len());
        for input in ns {
            let src = format!("_r.n({})", serde_json::to_string(input)?);
            let val: String = ctx.eval(src).map_err(|e| js_err(&ctx, e))?;
            n_out.insert(input.clone(), val);
        }
        for input in sigs {
            let src = format!("_r.sig({})", serde_json::to_string(input)?);
            let val: String = ctx.eval(src).map_err(|e| js_err(&ctx, e))?;
            sig_out.insert(input.clone(), val);
        }
        Ok((n_out, sig_out))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pruning_keeps_scripts_of_players_still_in_use() {
        let dir = std::env::temp_dir().join(format!("yt-rust-prune-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["old_tcl_x.js", "live_tcl_x.js", "new_tv_x.js", "new_tv_x.sts"] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        super::prune_player_cache(&dir, &["new_tv_x".to_owned(), "live_tcl_x".to_owned()]);
        assert!(!dir.join("old_tcl_x.js").exists());
        for name in ["live_tcl_x.js", "new_tv_x.js", "new_tv_x.sts"] {
            assert!(dir.join(name).exists(), "{name}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn finds_player_id_and_sts() {
        assert_eq!(
            player_id(
                r"var a='https:\/\/www.youtube.com\/s\/player\/5203c085\/www-widgetapi.vflset'"
            )
            .as_deref(),
            Some("5203c085")
        );
        assert_eq!(
            signature_timestamp("x={a:1,signatureTimestamp:20732,b:2}"),
            Some(20732)
        );
        assert_eq!(
            signature_timestamp("sts:123,sts:20733"),
            Some(20733)
        );
        assert_eq!(
            signature_timestamp("x={signatureTimestamp:20788001}"),
            Some(20788001)
        );
        let hls = "https://manifest.googlevideo.com/api/manifest/hls_variant/n/RAW_N_VAL/file/index.m3u8";
        assert_eq!(extract_manifest_n(hls).as_deref(), Some("RAW_N_VAL"));
        assert_eq!(
            replace_manifest_n(hls, "RAW_N_VAL", "SOLVED_N").as_deref(),
            Some("https://manifest.googlevideo.com/api/manifest/hls_variant/n/SOLVED_N/file/index.m3u8")
        );
    }

    #[test]
    fn appends_pot_to_plain_streaming_urls() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let solver = Solver::new(Path::new("."));
        let player = Player {
            id: "00000000".to_owned(),
            cache_key: "00000000_00000000".to_owned(),
            sts: 20732,
        };
        let mut sd = serde_json::json!({
            "hlsManifestUrl": "https://manifest.googlevideo.com/api/manifest/hls_variant/id/abc/file/index.m3u8",
            "adaptiveFormats": [
                { "itag": 137, "url": "https://example.com/videoplayback?itag=137&pot=old" },
                { "itag": 140, "url": "https://example.com/videoplayback?itag=140" }
            ]
        });
        rt.block_on(solver.solve_streaming_data(&player, &mut sd, Some("new_pot_tok")))
            .unwrap();
        let hls_url = sd["hlsManifestUrl"].as_str().unwrap();
        let v_url = sd["adaptiveFormats"][0]["url"].as_str().unwrap();
        let a_url = sd["adaptiveFormats"][1]["url"].as_str().unwrap();
        assert!(hls_url.contains("/pot/new_pot_tok/file/index.m3u8"));
        assert!(v_url.contains("pot=new_pot_tok") && !v_url.contains("pot=old"));
        assert!(a_url.contains("pot=new_pot_tok"));
    }

    #[test]
    fn replaces_existing_pot_in_hls_and_query_urls() {
        let hls = "https://manifest.googlevideo.com/api/manifest/hls_variant/id/abc/pot/old_tok/file/index.m3u8";
        assert_eq!(
            replace_pot_in_url(hls, "vid_tok"),
            "https://manifest.googlevideo.com/api/manifest/hls_variant/id/abc/pot/vid_tok/file/index.m3u8"
        );
        let hls_no_pot = "https://manifest.googlevideo.com/api/manifest/hls_variant/id/abc/file/index.m3u8";
        assert_eq!(
            replace_pot_in_url(hls_no_pot, "vid_tok"),
            "https://manifest.googlevideo.com/api/manifest/hls_variant/id/abc/pot/vid_tok/file/index.m3u8"
        );
        let direct = "https://rr1.googlevideo.com/videoplayback?itag=18&pot=old_tok&n=abc";
        let replaced = replace_pot_in_url(direct, "vid_tok");
        assert!(replaced.contains("pot=vid_tok") && !replaced.contains("pot=old_tok"));
    }

    #[test]
    fn loads_bundled_ejs_v09_solver_in_quickjs() {
        let tag = solver_tag_for(LIB, CORE);
        assert_eq!(tag.len(), 8);
        assert!(tag.bytes().all(|b| b.is_ascii_hexdigit()));
        validate_solver_bundle(LIB, CORE).unwrap();
    }

    #[test]
    #[ignore]
    fn live_preprocess_smoke_test() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let http = reqwest::Client::new();
            let tmp = std::env::temp_dir().join("yt-rust-ejs-smoke");
            let _ = std::fs::remove_dir_all(&tmp);
            let solver = Solver::new(&tmp);
            let t0 = Instant::now();
            let player = solver.prepare(&http).await.expect("prepare failed");
            eprintln!(
                "Prepared player id={} sts={} in {:?}",
                player.id,
                player.sts,
                t0.elapsed()
            );
            let (ns, sigs) = solver
                .solve_batch(
                    &player,
                    vec!["abcdefgh12345678".to_owned()],
                    vec![],
                )
                .await
                .expect("solve_batch failed");
            eprintln!("Solved n={ns:?} sigs={sigs:?}");
            let _ = std::fs::remove_dir_all(&tmp);
        });
    }
}
