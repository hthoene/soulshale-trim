//! The functions for AI agents in a real plugin host, without a server.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use soulshale_plugin::abi::hosting::ChildPlugin;
use soulshale_plugin::abi::interop::{CallRequest, Interop};
use soulshale_plugin::abi::{self, Bytes, HostRoot, PluginId, PluginInfo, Status, Str, status};
use soulshale_plugin::calls::{Data, PluginApi, apis};
use soulshale_plugin::{__private, data, record_size};
use soulshale_plugin_host::{NoWorlds, PluginHost, Settings};

use crate::TrimPlugin;
use crate::store::Store;
use crate::tests::{Fake, two_regions};

const TOOLS: &str = "soulshale-trim:tools";

/// The world of the plugin under test: 8 chunks nobody used.
static WORLD: OnceLock<Arc<Fake>> = OnceLock::new();

pub(crate) fn storage() -> Arc<dyn Store> {
    Arc::clone(WORLD.get_or_init(|| Arc::new(two_regions()))) as Arc<dyn Store>
}

static ROOT: OnceLock<&'static HostRoot> = OnceLock::new();

fn info() -> &'static PluginInfo {
    // SAFETY: the info is a static of the SDK.
    unsafe { &*__private::info::<__private::AsConcurrent<TrimPlugin>>() }
}

/// Keeps the host's table for calls in another plugin's name, then loads the plugin.
unsafe extern "C" fn load(root: *const HostRoot, id: PluginId) -> Status {
    // SAFETY: the host's table lives as long as the process.
    if let Some(root) = unsafe { root.as_ref() } {
        let _ = ROOT.set(root);
    }
    // SAFETY: as the host called it.
    unsafe { (info().load)(root, id) }
}

extern "C" fn entry() -> *const PluginInfo {
    Box::leak(Box::new(PluginInfo { load, ..*info() }))
}

/// The answer of a function to another native plugin.
fn call(function: &str, request: Data) -> Data {
    PluginApi::new(TOOLS, (1, 1))
        .call_from_thread(function, request)
        .expect("the function answers")
}

unsafe extern "C" fn ignore(_: *mut std::ffi::c_void, _: Bytes) {}

/// What a plugin in a sandbox gets that nobody has given a right.
fn call_from_sandbox(function: &str, request: &Data) -> Status {
    static CHILD: OnceLock<PluginId> = OnceLock::new();
    let child = *CHILD.get_or_init(|| {
        let id = Str::new("sandboxed");
        let child = ChildPlugin {
            size: record_size::<ChildPlugin>(),
            id,
            name: id,
            version: Str::new("1"),
            description: Str::EMPTY,
            authors: Str::EMPTY,
            website: Str::EMPTY,
            group: Str::EMPTY,
            flags: 0,
            sha256: Str::EMPTY,
        };
        // SAFETY: the texts are static.
        let child = unsafe { soulshale_plugin::raw::hosting::add_child(&child) };
        let child = child.expect("a plugin in a sandbox");
        let running = abi::hosting::child_state::ENABLED;
        soulshale_plugin::raw::hosting::set_child_state(child, running).expect("it runs");
        child
    });
    let root = ROOT.get().expect("the plugin is loaded");
    let name = Str::new(Interop::NAME);
    let mut minor = 0;
    // SAFETY: the host's table, asked for by its name and version; it lives as long as the process.
    let interop = unsafe {
        let table = (root.interface)(child, name, Interop::MAJOR, Interop::MINOR, &raw mut minor);
        table.cast::<Interop>().as_ref()
    };
    let interop = interop.expect("the interface");
    let mut number = 0;
    let (api, function) = (Str::new(TOOLS), Str::new(function));
    // SAFETY: the texts and the number outlive the call.
    let found = unsafe { (interop.find)(child, api, 1, 1, function, &raw mut number) };
    assert_eq!(found, status::OK);
    let request = request.encode().expect("a request");
    let request = CallRequest {
        size: record_size::<CallRequest>(),
        identity: 0,
        function: number,
        data: Bytes::new(&request),
        flags: 0,
    };
    let sink = abi::ByteSink {
        size: record_size::<abi::ByteSink>(),
        state: std::ptr::null_mut(),
        write: ignore,
    };
    // SAFETY: the request and the sink outlive the call; without a context it touches no world.
    unsafe {
        (interop.call)(
            child,
            std::ptr::null_mut(),
            &raw const request,
            &raw const sink,
        )
    }
}

/// The names of the functions `describe` tells of one class.
fn described(class: &str) -> Vec<String> {
    let tools: Vec<Data> = call("describe", data!({})).get("tools").expect("tools");
    let of = |tool: &Data| tool.get::<String>("class").expect("a class") == class;
    let names = tools.iter().filter(|tool| of(tool));
    names
        .map(|tool| tool.get("name").expect("a name"))
        .collect()
}

/// Loads and enables the plugin in a folder of its own with this `config.toml`.
fn start(config: &str) -> (PluginHost, PathBuf) {
    let dir = std::env::temp_dir().join(format!("soulshale-trim-agent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("soulshale-trim")).expect("a folder");
    let file = dir.join("soulshale-trim/config.toml");
    std::fs::write(&file, config).expect("a config.toml");
    let settings = Settings {
        enabled: true,
        ..Settings::default()
    };
    let host = PluginHost::load(&dir, settings);
    host.load_linked(include_str!("../plugin.toml"), entry)
        .expect("the plugin loads");
    // The SDK's hook tells a panic to the host's log; a failed test has to tell it here.
    drop(std::panic::take_hook());
    host.enable_all(&mut NoWorlds);
    (host, file)
}

/// Every function is offered, and only what may be open is.
fn check_offer(open: &[&str]) {
    let apis = apis().expect("the offers");
    let tools = apis.iter().find(|api| api.name == TOOLS);
    let tools = tools.expect("the description is valid");
    let found = tools.functions.iter().filter(|f| f.open);
    let mut found: Vec<&str> = found.map(|f| f.name.as_str()).collect();
    found.sort_unstable();
    assert_eq!(found, open);
}

/// Follows an order to its end.
fn follow(begun: &Data) -> Data {
    let id: String = begun.get("order").expect("an order");
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let state = call("order", data!({ "order": &id }));
        if state.field("end").is_some() {
            return state;
        }
        assert!(Instant::now() < until, "the order never ends: {state:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn an_agent_scans_trims_and_undoes_only_with_the_right() {
    let (host, file) = start(include_str!("../config.toml"));
    check_offer(&["describe", "get_settings"]);
    assert_eq!(
        described("danger"),
        ["confirm_trim", "continue_trim", "undo_trim", "purge_undo"]
    );
    let left = || WORLD.get().expect("the world").count();
    let refused = |answer: Data| answer.get::<String>("refused").expect("a refusal");
    let request = data!({ "world": "minecraft:overworld" });

    for function in [
        "get_status",
        "scan_world",
        "confirm_trim",
        "undo_trim",
        "purge_undo",
        "order",
    ] {
        let answer = call_from_sandbox(function, &request);
        assert_eq!(answer, status::DENIED, "{function}");
    }
    let nowhere = data!({ "world": "minecraft:nowhere" });
    assert_eq!(refused(call("scan_world", nowhere)), "not-found");
    let too_long = data!({ "world": "minecraft:overworld", "inhabited_seconds": 3601 });
    assert_eq!(refused(call("scan_world", too_long)), "limit");
    assert_eq!(refused(call("confirm_trim", request.clone())), "not-found");
    assert_eq!(refused(call("pause_trim", request.clone())), "not-found");

    let done = follow(&call("scan_world", request.clone()));
    assert_eq!(done.get::<String>("end").as_deref(), Ok("done"), "{done:?}");
    assert_eq!(left(), 8, "a scan removes nothing");
    let plans: Vec<Data> = call("get_status", data!({})).get("plans").expect("plans");
    assert_eq!(plans[0].get("chunks_to_remove"), Ok(8));

    let preview = data!({ "world": "minecraft:overworld", "_by": data!({ "preview": true }) });
    let would = |function| call(function, preview.clone()).get::<Data>("would");
    let trim: Data = would("confirm_trim")
        .and_then(|w| w.get("trim"))
        .expect("a plan");
    assert_eq!(trim.get("chunks_to_remove"), Ok(8));
    assert_eq!(left(), 8, "a preview removes nothing");
    assert_eq!(refused(call("undo_trim", preview.clone())), "not-found");
    assert_eq!(refused(call("continue_trim", preview.clone())), "not-found");
    let bound = data!({ "world": "minecraft:overworld", "_by": data!({ "blocks": 1 }) });
    for function in ["confirm_trim", "undo_trim", "continue_trim"] {
        assert_eq!(
            refused(call(function, bound.clone())),
            "not-heeded",
            "{function}"
        );
    }

    let done = follow(&call("confirm_trim", request.clone()));
    assert_eq!(done.get::<String>("end").as_deref(), Ok("done"), "{done:?}");
    assert_eq!(left(), 0);
    let back: Data = would("undo_trim")
        .and_then(|w| w.get("put_back"))
        .expect("a trim");
    assert_eq!(back.get("chunks_removed"), Ok(8));
    assert_eq!(left(), 0, "a preview puts nothing back");
    let done = follow(&call("undo_trim", request.clone()));
    assert_eq!(done.get::<String>("end").as_deref(), Ok("done"), "{done:?}");
    assert_eq!(left(), 8);
    assert_eq!(
        would("purge_undo").and_then(|w| w.get("delete_undo_stores")),
        Ok(1)
    );
    let status = call("get_status", data!({}));
    assert_eq!(
        status.get("undo_store_count"),
        Ok(1),
        "a preview deletes nothing"
    );
    let done = follow(&call("purge_undo", request));
    assert_eq!(done.get::<String>("end").as_deref(), Ok("done"), "{done:?}");
    let status = call("get_status", data!({}));
    assert_eq!(status.get("undo_store_count"), Ok(0));

    host.disable_all(&mut NoWorlds);
    let _ = std::fs::remove_dir_all(file.ancestors().nth(2).expect("the folder"));
}
