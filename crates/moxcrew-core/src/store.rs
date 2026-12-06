//! One locked writer owns the canonical append-only log. Projections are
//! disposable caches rebuilt on open/recovery and durable append. Reads clone
//! validated in-memory state instead of replaying and fsyncing the whole log.
use crate::domain::{project_events, validate_event};
use crate::{Error, Result};
use fs2::FileExt;
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

const PROJECTIONS: &[(&str, &str)] = &[
    ("observation", "observation.json"),
    ("work", "work-items.json"),
    ("workspaces", "workspaces.json"),
    ("packs", "agent-packs.json"),
    ("teams", "agent-teams.json"),
    ("projectMemory", "project-memory.json"),
    ("projectDecisions", "project-decisions.json"),
    ("sharedMemory", "shared-memory.json"),
];

pub struct Store {
    directory: PathBuf,
    // Keep the exclusive OS lock alive for the entire host lifetime. The
    // in-process mutex additionally serializes transaction/read/write paths.
    _writer_lock: File,
    lock_fingerprint: Fingerprint,
    writer: Mutex<State>,
}
struct State {
    events: Vec<Value>,
    projected: Value,
    reader: Value,
    valid_bytes: u64,
    incomplete_tail: bool,
    fingerprint: Option<Fingerprint>,
    cache_dirty: bool,
    poisoned: bool,
}
fn read_payload(payload: &Value) -> Value {
    let mut input = payload.clone();
    if let Some(fields) = input.as_object_mut() {
        for key in ["commandId", "createdAt", "expiresAt"] {
            fields.remove(key);
        }
    }
    input
}
#[derive(PartialEq)]
struct Fingerprint {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
    #[cfg(windows)]
    created: u64,
}
pub(crate) fn linked(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}
fn checked_metadata(path: &Path, directory: bool) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if linked(&metadata) {
                return Err(Error("PRIVATE_STORAGE_LINK_NOT_ALLOWED".into()));
            }
            if if directory {
                !metadata.is_dir()
            } else {
                !metadata.is_file()
            } {
                return Err(Error("PRIVATE_STORAGE_TYPE_INVALID".into()));
            }
            #[cfg(unix)]
            if !directory {
                use std::os::unix::fs::MetadataExt;
                if metadata.nlink() != 1 {
                    return Err(Error("PRIVATE_STORAGE_HARD_LINK_NOT_ALLOWED".into()));
                }
            }
            Ok(Some(metadata))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn existing_private_file(path: &Path) -> Result<Option<fs::Metadata>> {
    let metadata = checked_metadata(path, false)?;
    #[cfg(windows)]
    if metadata.is_some() {
        // Stable std metadata does not expose the Windows hard-link count.
        // Open the reparse point itself and query the handle before any ACL.
        let file = private_options().read(true).open(path)?;
        checked_handle(&file)?;
    }
    Ok(metadata)
}
fn file_fingerprint(path: &Path) -> Result<Option<Fingerprint>> {
    existing_private_file(path)?
        .map(|metadata| fingerprint(&metadata))
        .transpose()
}
fn fingerprint(metadata: &fs::Metadata) -> Result<Fingerprint> {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    #[cfg(windows)]
    use std::os::windows::fs::MetadataExt;
    Ok(Fingerprint {
        len: metadata.len(),
        modified: metadata.modified()?,
        #[cfg(unix)]
        identity: (
            metadata.dev(),
            metadata.ino(),
            metadata.ctime(),
            metadata.ctime_nsec(),
        ),
        #[cfg(windows)]
        created: metadata.creation_time(),
    })
}
fn checked_handle(file: &File) -> Result<()> {
    let metadata = file.metadata()?;
    if linked(&metadata) || !metadata.is_file() {
        return Err(Error("PRIVATE_STORAGE_TYPE_INVALID".into()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.nlink() != 1 {
            return Err(Error("PRIVATE_STORAGE_HARD_LINK_NOT_ALLOWED".into()));
        }
    }
    #[cfg(windows)]
    {
        use std::{mem::MaybeUninit, os::windows::io::AsRawHandle};
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        let mut information = MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), information.as_mut_ptr()) }
            == 0
        {
            return Err(Error("PRIVATE_STORAGE_LINK_CHECK_FAILED".into()));
        }
        if unsafe { information.assume_init() }.nNumberOfLinks != 1 {
            return Err(Error("PRIVATE_STORAGE_HARD_LINK_NOT_ALLOWED".into()));
        }
    }
    Ok(())
}

pub fn private_directory(directory: &Path) -> Result<()> {
    checked_metadata(directory, true)?;
    fs::create_dir_all(directory)?;
    checked_metadata(directory, true)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let directory_handle = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
            .open(directory)?;
        directory_handle.set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(windows)]
    windows_private_acl(directory, true)?;
    Ok(())
}
/// Restrict an existing private state file before consuming it. Missing files
/// are harmless; their creation inherits the already protected data directory.
pub fn secure_file(path: &Path) -> Result<()> {
    match checked_metadata(path, false)? {
        Some(_) => {
            let file = private_options().read(true).open(path)?;
            checked_handle(&file)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o600))?;
            }
            #[cfg(windows)]
            windows_private_acl(path, false)?;
            Ok(())
        }
        None => Ok(()),
    }
}
/// Return a checked private reader so callers can apply their own byte limits.
/// Never follow a symbolic link, reparse point or multiply linked inode.
pub fn open_private_reader(path: &Path) -> Result<File> {
    secure_file(path)?;
    let file = private_options().read(true).open(path)?;
    checked_handle(&file)?;
    Ok(file)
}
/// Read a regular private file without following a symbolic link/reparse point.
pub fn read_private_file(path: &Path) -> Result<Vec<u8>> {
    let mut file = open_private_reader(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(windows)]
fn windows_private_acl(path: &Path, directory: bool) -> Result<()> {
    use std::{
        ffi::c_void,
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        ptr::{null, null_mut},
        sync::OnceLock,
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, LocalFree, HANDLE},
        Security::Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            SetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
        },
        Security::{
            GetSecurityDescriptorDacl, GetTokenInformation, TokenUser, DACL_SECURITY_INFORMATION,
            PROTECTED_DACL_SECURITY_INFORMATION, TOKEN_QUERY, TOKEN_USER,
        },
        Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    struct Token(HANDLE);
    impl Drop for Token {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    struct Local(*mut c_void);
    impl Drop for Local {
        fn drop(&mut self) {
            unsafe {
                LocalFree(self.0);
            }
        }
    }
    fn permission_error() -> Error {
        Error("PRIVATE_STORAGE_PERMISSIONS_FAILED".into())
    }
    static OWNER_SID: OnceLock<String> = OnceLock::new();
    let sid = if let Some(sid) = OWNER_SID.get() {
        sid.clone()
    } else {
        // Query the process identity; an environment variable or account name
        // cannot substitute an attacker-selected SID in the security descriptor.
        let mut handle = null_mut();
        unsafe {
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) == 0 {
                return Err(permission_error());
            }
        }
        let token = Token(handle);
        let mut needed = 0u32;
        unsafe {
            GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut needed);
        }
        if (needed as usize) < std::mem::size_of::<TOKEN_USER>() || needed > 65536 {
            return Err(permission_error());
        }
        // TOKEN_USER contains pointers and needs pointer-aligned storage.
        let mut storage = vec![0u64; (needed as usize).div_ceil(8)];
        unsafe {
            if GetTokenInformation(
                token.0,
                TokenUser,
                storage.as_mut_ptr().cast(),
                needed,
                &mut needed,
            ) == 0
            {
                return Err(permission_error());
            }
        }
        let user = unsafe { &*storage.as_ptr().cast::<TOKEN_USER>() };
        let mut sid_ptr = null_mut();
        unsafe {
            if ConvertSidToStringSidW(user.User.Sid, &mut sid_ptr) == 0 {
                return Err(permission_error());
            }
        }
        let sid_allocation = Local(sid_ptr.cast());
        let mut length = 0usize;
        unsafe {
            while length < 256 && *sid_ptr.add(length) != 0 {
                length += 1;
            }
        }
        if length == 256 {
            return Err(permission_error());
        }
        let sid = String::from_utf16(unsafe { std::slice::from_raw_parts(sid_ptr, length) })
            .map_err(|_| permission_error())?;
        drop(sid_allocation);
        let _ = OWNER_SID.set(sid.clone());
        sid
    };
    // SetSecurityInfo documents MAXIMUM_ALLOWED handles as not propagating
    // changes to existing children. This protects unrelated hard-link targets
    // while still allowing new children to inherit the directory ACL.
    const MAXIMUM_ALLOWED: u32 = 0x02000000;
    let file = OpenOptions::new()
        .access_mode(MAXIMUM_ALLOWED)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    if directory {
        let metadata = file.metadata()?;
        if linked(&metadata) || !metadata.is_dir() {
            return Err(Error("PRIVATE_STORAGE_TYPE_INVALID".into()));
        }
    } else {
        checked_handle(&file)?;
    }
    let inheritance = if directory { "OICI" } else { "" };
    let sddl: Vec<u16> = format!("D:P(A;{inheritance};FA;;;{sid})(A;{inheritance};FA;;;SY)")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mut descriptor = null_mut();
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        ) == 0
        {
            return Err(permission_error());
        }
    }
    let descriptor_allocation = Local(descriptor);
    let mut present = 0;
    let mut defaulted = 0;
    let mut dacl = null_mut();
    unsafe {
        if GetSecurityDescriptorDacl(descriptor, &mut present, &mut dacl, &mut defaulted) == 0
            || present == 0
            || dacl.is_null()
        {
            return Err(permission_error());
        }
    }
    // Replace (rather than merge) the DACL and block inherited grants. Existing
    // explicit Everyone/Users ACEs must not survive an owner-selected directory.
    let status = unsafe {
        SetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            dacl,
            null(),
        )
    };
    drop(descriptor_allocation);
    if status != 0 {
        return Err(permission_error());
    }
    Ok(())
}
fn private_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
        options.custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x00200000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    options
}
fn private_file(file: &File) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    {
        let _ = file;
    }
    Ok(())
}
fn directory_sync(directory: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
            .open(directory)?
            .sync_all()?;
    }
    // Windows std File cannot open a directory for fsync. rename() uses
    // MoveFileExW(REPLACE_EXISTING), keeping the old target until replacement.
    #[cfg(not(unix))]
    {
        let _ = directory;
    }
    Ok(())
}
/// Write and fsync a private same-directory temporary, then atomically replace
/// the target. Never remove the old target before the successful rename.
/// Windows files receive a protected current-owner+SYSTEM DACL, while Unix
/// enforces 0600 independently of the caller's umask.
pub fn atomic_write(target: &Path, bytes: &[u8]) -> Result<()> {
    let directory = target
        .parent()
        .ok_or_else(|| Error("INVALID_STORAGE_PATH".into()))?;
    private_directory(directory)?;
    existing_private_file(target)?;
    let filename = target
        .file_name()
        .ok_or_else(|| Error("INVALID_STORAGE_PATH".into()))?
        .to_string_lossy();
    let temporary = directory.join(format!(".{filename}.{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut options = private_options();
        let mut file = options.write(true).create_new(true).open(&temporary)?;
        checked_handle(&file)?;
        secure_file(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, target)?;
        directory_sync(directory)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

impl Store {
    pub fn open(directory: PathBuf) -> Result<Self> {
        private_directory(&directory)?;
        let lock_path = directory.join("writer.lock");
        checked_metadata(&lock_path, false)?;
        let lock = private_options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)?;
        checked_handle(&lock)?;
        lock.try_lock_exclusive()
            .map_err(|_| Error("LOCAL_WRITER_ALREADY_RUNNING".into()))?;
        private_file(&lock)?;
        secure_file(&lock_path)?;
        let lock_fingerprint = fingerprint(&lock.metadata()?)?;
        if file_fingerprint(&lock_path)?.as_ref() != Some(&lock_fingerprint) {
            return Err(Error("LOCAL_WRITER_LOCK_CHANGED".into()));
        }
        // Replay once before returning a host. Missing/stale cache files cannot
        // hide canonical corruption, and reads never write projection files.
        let state = Self::read_log(&directory)?;
        let store = Self {
            directory,
            _writer_lock: lock,
            lock_fingerprint,
            writer: Mutex::new(state),
        };
        {
            let mut state = store.guard()?;
            store.write_projections(&state.projected)?;
            state.cache_dirty = false;
        }
        Ok(store)
    }
    fn guard(&self) -> Result<std::sync::MutexGuard<'_, State>> {
        self.writer
            .lock()
            .map_err(|_| Error("LOCAL_WRITER_POISONED".into()))
    }
    fn read_log(directory: &Path) -> Result<State> {
        let path = directory.join("events.jsonl");
        let bytes = if checked_metadata(&path, false)?.is_some() {
            read_private_file(&path)?
        } else {
            Vec::new()
        };
        let incomplete_tail = !bytes.is_empty() && bytes.last() != Some(&b'\n');
        let valid_bytes = if incomplete_tail {
            bytes
                .iter()
                .rposition(|b| *b == b'\n')
                .map(|i| i + 1)
                .unwrap_or(0)
        } else {
            bytes.len()
        };
        let complete = std::str::from_utf8(&bytes[..valid_bytes])
            .map_err(|_| Error("LOCAL_STORAGE_CORRUPT: invalid UTF-8".into()))?;
        let mut events = Vec::new();
        if !complete.is_empty() {
            for line in complete[..complete.len() - 1].split('\n') {
                if line.is_empty() {
                    return Err(Error("LOCAL_STORAGE_CORRUPT: empty complete record".into()));
                }
                let event: Value = serde_json::from_str(line).map_err(|_| {
                    Error("LOCAL_STORAGE_CORRUPT: malformed complete record".into())
                })?;
                events.push(event);
            }
        }
        let projected = project_events(&events)?;
        let reader_path = directory.join("shared-memory-reader.json");
        let reader = if checked_metadata(&reader_path, false)?.is_some() {
            let mut bytes = Vec::new();
            open_private_reader(&reader_path)?
                .take((crate::shared_memory::MAX_READER_BYTES + 1) as u64)
                .read_to_end(&mut bytes)?;
            serde_json::from_slice::<Value>(&bytes)
                .ok()
                .filter(|v| crate::shared_memory::validate_reader(v).is_ok())
                .unwrap_or_else(crate::shared_memory::empty_reader)
        } else {
            crate::shared_memory::empty_reader()
        };
        let reader = crate::shared_memory::prune_reader(&reader, &projected["sharedMemory"]);
        let fingerprint = file_fingerprint(&path)?;
        if fingerprint
            .as_ref()
            .is_some_and(|f| f.len != bytes.len() as u64)
        {
            return Err(Error("LOCAL_STORAGE_EXTERNAL_CHANGE".into()));
        }
        Ok(State {
            events,
            projected,
            reader,
            valid_bytes: valid_bytes as u64,
            incomplete_tail,
            fingerprint,
            cache_dirty: true,
            poisoned: false,
        })
    }
    fn ensure_unchanged(&self, state: &State) -> Result<()> {
        if state.poisoned {
            return Err(Error("LOCAL_WRITER_RECOVERY_REQUIRED".into()));
        }
        self.ensure_lock()?;
        if file_fingerprint(&self.directory.join("events.jsonl"))? != state.fingerprint {
            return Err(Error("LOCAL_STORAGE_EXTERNAL_CHANGE".into()));
        }
        Ok(())
    }
    fn ensure_lock(&self) -> Result<()> {
        if checked_metadata(&self.directory, true)?.is_none()
            || file_fingerprint(&self.directory.join("writer.lock"))?.as_ref()
                != Some(&self.lock_fingerprint)
        {
            return Err(Error("LOCAL_WRITER_LOCK_CHANGED".into()));
        }
        Ok(())
    }
    pub fn read_events(&self) -> Result<Vec<Value>> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        Ok(state.events.clone())
    }
    pub(crate) fn creation_jobs(&self, data_dir: &Path) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        crate::creation::project_jobs(data_dir, &state.events, &state.projected)
    }
    pub(crate) fn read_conversation(&self, payload: &Value) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        crate::conversation::read(&self.directory, &state.events, &state.projected, payload)
    }
    pub fn projections(&self) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        Ok(state.projected.clone())
    }
    /// Operational snapshots never clone source text or subject bindings.
    pub fn runtime_projections(&self) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        let mut bundle = serde_json::Map::new();
        for key in ["observation", "work", "workspaces", "packs", "teams"] {
            bundle.insert(key.into(), state.projected[key].clone());
        }
        let crews = state.projected.get("projectCrews").map(|crews| serde_json::json!({"revision":crews["revision"],"crews":crews["crews"],"missions":crews["missions"]})).unwrap_or_else(|| serde_json::json!({"revision":0,"crews":[],"missions":[]}));
        bundle.insert("projectCrews".into(), crews);
        if let Some(workflows) = state.projected.get("projectWorkflows") {
            bundle.insert(
                "projectWorkflows".into(),
                crate::project_workflows::metadata(workflows),
            );
        }
        if let Some(capabilities) = state.projected.get("projectCapabilities") {
            bundle.insert(
                "projectCapabilities".into(),
                crate::project_capabilities::metadata(capabilities),
            );
        }
        bundle.insert(
            "projectMemory".into(),
            crate::project_memory::metadata(&state.projected["projectMemory"]),
        );
        bundle.insert(
            "projectDecisions".into(),
            crate::decisions::metadata(&state.projected["projectDecisions"]),
        );
        bundle.insert(
            "sharedMemory".into(),
            crate::shared_memory::metadata(
                &state.projected["sharedMemory"],
                &state.reader,
                &Value::Null,
            ),
        );
        if let Some(memory) = state.projected.get("agentMemory") {
            let mut memory = memory.clone();
            for context in memory["contexts"].as_array_mut().into_iter().flatten() {
                let current = state.projected["projectDecisions"]["projects"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|p| p["projectId"] == context["projectId"])
                    .map(|p| p["revision"].clone())
                    .unwrap_or(Value::Null);
                context["currentDecisionRevision"] = current.clone();
                context["stale"] = serde_json::json!(context["decisionRevision"] != current);
            }
            bundle.insert("agentMemory".into(), memory);
        }
        if let Some(extraction) = state.projected.get("projectExtraction") {
            bundle.insert(
                "projectExtraction".into(),
                crate::extraction::metadata(extraction),
            );
        }
        Ok(Value::Object(bundle))
    }
    pub(crate) fn extraction_runtime_state(&self, active_job: Option<&str>) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        let projection = &state.projected["projectExtraction"];
        let meta = crate::extraction::metadata(projection);
        let jobs = projection["jobs"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let active = active_job.and_then(|id| jobs.iter().find(|j| j["jobId"] == id));
        Ok(
            serde_json::json!({"sourceRevision":state.projected["projectMemory"]["revision"].as_u64().unwrap_or(0),
            "revision":projection["revision"].as_u64().unwrap_or(0),
            "enabled":meta["projects"].as_array().into_iter().flatten().any(|p|p["enabled"]==true),
            "nextJobId":jobs.iter().find(|j|j["status"]=="queued").map(|j|j["jobId"].clone()),
            "active":active.map(|j|serde_json::json!({"status":j["status"],"attempt":j["attempt"],"ownerEpoch":j["ownerEpoch"]}))}),
        )
    }
    pub(crate) fn agent_memory_scope(&self, work_id: &str, run_id: &str) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        let lookup = |key: &str, field: &str, value: &str| {
            state.projected["work"][key]
                .as_array()
                .into_iter()
                .flatten()
                .find(|row| row[field] == value)
                .cloned()
                .unwrap_or(Value::Null)
        };
        let context = state.projected["agentMemory"]["contexts"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| c["runId"] == run_id)
            .cloned()
            .unwrap_or(Value::Null);
        let project = &context["projectId"];
        let binding = state.projected["projectMemory"]["bindings"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|b| b["subjectKind"] == "work" && b["subjectId"] == work_id)
            .map(|b| b["projectId"].clone())
            .unwrap_or(Value::Null);
        let manifest = state.projected["projectDecisions"]["projects"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["projectId"] == *project)
            .cloned()
            .unwrap_or_else(|| serde_json::json!({"projectId":project,"revision":0}));
        let name = state.projected["projectMemory"]["projects"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["projectId"] == *project)
            .map(|p| p["name"].clone())
            .unwrap_or(Value::Null);
        let intent = run_id.strip_prefix("run:").unwrap_or("");
        let terminal_start = state.events.iter().any(|e| {
            (e["type"] == "command.receipted" && e["payload"]["receipt"]["intentId"] == intent)
                || (e["type"] == "run.start_unknown" && e["payload"]["intentId"] == intent)
        });
        Ok(
            serde_json::json!({"context":context,"binding":binding,"manifest":manifest,
            "name":name,"work":lookup("items","workItemId",work_id),
            "run":lookup("runs","runId",run_id),"terminalStart":terminal_start}),
        )
    }
    pub fn read_memory(&self, payload: &Value) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        let mut input = payload.clone();
        if let Some(fields) = input.as_object_mut() {
            for key in ["commandId", "createdAt", "expiresAt"] {
                fields.remove(key);
            }
        }
        let mut page = crate::project_memory::read(&state.projected["projectMemory"], &input)?;
        let extraction = &state.projected["projectExtraction"];
        page["extractionRevision"] =
            serde_json::json!(extraction["revision"].as_u64().unwrap_or(0));
        for source in page["sources"].as_array_mut().into_iter().flatten() {
            let job = extraction["jobs"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|job| {
                    job["projectId"] == source["projectId"]
                        && job["sourceId"] == source["sourceId"]
                        && job["sourceRevision"] == source["revision"]
                        && job["extractorVersion"] == crate::extraction::VERSION
                });
            source["extractionJob"] = job
                .map(|job| {
                    let row: serde_json::Map<String, Value> = [
                        "jobId",
                        "projectId",
                        "sourceId",
                        "sourceRevision",
                        "status",
                        "attempt",
                        "reasonCode",
                        "proposalIds",
                        "skippedDuplicates",
                    ]
                    .into_iter()
                    .map(|key| (key.into(), job[key].clone()))
                    .collect();
                    Value::Object(row)
                })
                .unwrap_or(Value::Null);
        }
        Ok(page)
    }
    pub fn read_decisions(&self, payload: &Value) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        crate::decisions::read_list(&state.projected["projectDecisions"], &read_payload(payload))
    }
    pub fn read_decision(&self, payload: &Value) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        let mut detail = crate::decisions::read_detail(
            &state.projected["projectDecisions"],
            &read_payload(payload),
        )?;
        if let Some(mut provenance) = crate::extraction::provenance(
            &state.projected["projectExtraction"],
            detail["decision"]["decisionId"].as_str().unwrap(),
        ) {
            if let Some(generator) = provenance["generator"].as_object().cloned() {
                for (key, value) in generator {
                    provenance[key] = value;
                }
            }
            detail["decision"]["extraction"] = provenance;
        }
        Ok(detail)
    }
    pub fn search_decisions(&self, payload: &Value) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        crate::retrieval::search_local(&state.projected["projectDecisions"], &read_payload(payload))
    }
    pub fn shared_metadata(&self, connection: &Value) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        Ok(crate::shared_memory::metadata(
            &state.projected["sharedMemory"],
            &state.reader,
            connection,
        ))
    }
    pub fn shared_mapping(&self, project: &str) -> Result<Option<Value>> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        Ok(state.projected["sharedMemory"]["mappings"]
            .as_array()
            .and_then(|ms| ms.iter().find(|m| m["projectId"] == project))
            .cloned())
    }
    pub(crate) fn shared_search_scope(&self, project: &str, connection: &Value) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        let projected = &state.projected["sharedMemory"];
        if !projected["projects"]
            .as_array()
            .is_some_and(|ps| ps.iter().any(|p| p["projectId"] == project))
        {
            return Err(Error("PROJECT_NOT_FOUND".into()));
        }
        let mapping = projected["mappings"]
            .as_array()
            .and_then(|ms| ms.iter().find(|m| m["projectId"] == project))
            .ok_or_else(|| Error("MEMORY_PROJECT_NOT_LINKED".into()))?;
        if mapping["connection"] != *connection {
            return Err(Error("MEMORY_CONNECTION_CHANGED".into()));
        }
        if mapping["sharedProjectId"].as_str().is_none() || mapping["role"].is_null() {
            return Err(Error("MEMORY_PROJECT_NOT_LINKED".into()));
        }
        if mapping["enabled"] != true {
            return Err(Error("MEMORY_SHARING_DISABLED".into()));
        }
        let metadata = crate::shared_memory::metadata(projected, &state.reader, connection);
        Ok(serde_json::json!({"revision":metadata["revision"],"mapping":mapping}))
    }
    pub fn read_shared_memory(&self, payload: &Value, connection: &Value) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        crate::shared_memory::read_list(
            &state.projected["sharedMemory"],
            &state.reader,
            connection,
            &read_payload(payload),
        )
    }
    pub fn read_shared_decision(&self, payload: &Value, connection: &Value) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        crate::shared_memory::read_detail(
            &state.projected["sharedMemory"],
            &state.reader,
            connection,
            &read_payload(payload),
        )
    }
    pub fn commit_shared_cache(
        &self,
        project: &str,
        connection: &Value,
        manifest: &Value,
        records: &[Value],
    ) -> Result<()> {
        let mut state = self.guard()?;
        self.ensure_unchanged(&state)?;
        let reader = crate::shared_memory::merge_reader(
            &state.reader,
            &state.projected["sharedMemory"],
            project,
            connection,
            manifest,
            records,
        )?;
        atomic_write(
            &self.directory.join("shared-memory-reader.json"),
            &serde_json::to_vec(&reader)?,
        )?;
        state.reader = reader;
        Ok(())
    }
    pub fn workspace_project(&self, workspace_id: &str) -> Result<Option<String>> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        Ok(state.projected["projectMemory"]["projects"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| {
                p["workspaceIds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|w| w == workspace_id)
            })
            .and_then(|p| p["projectId"].as_str())
            .map(str::to_owned))
    }
    pub(crate) fn coding_subjects(&self, payload: &Value) -> Result<Value> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        let memory = &state.projected["projectMemory"];
        let project = &payload["projectId"];
        if !project.is_string()
            || !crate::work::array(memory, "projects")
                .iter()
                .any(|record| record["projectId"] == *project)
        {
            return Err(Error("PROJECT_NOT_FOUND".into()));
        }
        let mut work = Vec::new();
        let mut teams = Vec::new();
        for binding in crate::work::array(memory, "bindings")
            .iter()
            .filter(|b| b["projectId"] == *project)
        {
            if binding["subjectKind"] == "work" {
                work.push(&binding["subjectId"]);
            } else if binding["subjectKind"] == "team" {
                teams.push(&binding["subjectId"]);
            }
        }
        Ok(
            serde_json::json!({"reasonCode":"PROJECT_CODING_READ","commandId":payload["commandId"],
            "projectId":project,"revision":memory["revision"],"workItemIds":work,"teamIds":teams}),
        )
    }

    pub fn subject_project(&self, kind: &str, subject_id: &str) -> Result<Option<String>> {
        if !["work", "team"].contains(&kind) {
            return Err(Error("INVALID_PROJECT_SUBJECT".into()));
        }
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        Ok(state.projected["projectMemory"]["bindings"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|b| b["subjectKind"] == kind && b["subjectId"] == subject_id)
            .and_then(|b| b["projectId"].as_str())
            .map(str::to_owned))
    }
    pub fn event_cursor(&self) -> Result<(usize, Option<String>)> {
        let state = self.guard()?;
        self.ensure_unchanged(&state)?;
        Ok((
            state.events.len(),
            state
                .events
                .last()
                .and_then(|e| e["recordedAt"].as_str())
                .map(str::to_owned),
        ))
    }
    pub fn append(&self, additions: Vec<Value>) -> Result<()> {
        let mut state = self.guard()?;
        self.ensure_unchanged(&state)?;
        self.append_locked(&mut state, additions)
    }
    pub fn transaction<F>(&self, build: F) -> Result<Value>
    where
        F: FnOnce(&[Value]) -> Result<(Vec<Value>, Value)>,
    {
        let mut state = self.guard()?;
        self.ensure_unchanged(&state)?;
        let (additions, result) = build(&state.events)?;
        self.append_locked(&mut state, additions)?;
        Ok(result)
    }
    fn append_locked(&self, state: &mut State, additions: Vec<Value>) -> Result<()> {
        if additions.is_empty() && !state.incomplete_tail {
            if state.cache_dirty {
                self.write_projections(&state.projected)?;
                state.cache_dirty = false;
            }
            return Ok(());
        }
        let mut combined = state.events.clone();
        for event in &additions {
            validate_event(event)?;
        }
        combined.extend(additions.iter().cloned());
        let projected = project_events(&combined)?;
        let mut bytes = Vec::new();
        for event in additions {
            serde_json::to_writer(&mut bytes, &event)?;
            bytes.push(b'\n');
        }
        let path = self.directory.join("events.jsonl");
        let durable = (|| -> Result<()> {
            existing_private_file(&path)?;
            let mut file = private_options()
                .read(true)
                .append(!state.incomplete_tail)
                .write(state.incomplete_tail)
                .create(true)
                .open(&path)?;
            checked_handle(&file)?;
            private_file(&file)?;
            secure_file(&path)?;
            if state.incomplete_tail {
                file.set_len(state.valid_bytes)?;
                file.seek(SeekFrom::End(0))?;
                file.sync_all()?;
            }
            if !bytes.is_empty() {
                file.write_all(&bytes)?;
                file.sync_all()?;
            }
            drop(file);
            directory_sync(&self.directory)?;
            Ok(())
        })();
        if let Err(error) = durable {
            // A failed write/fsync may have changed some complete records. Do
            // not serve a stale cache or retry a side effect before recovery.
            state.poisoned = true;
            return Err(error);
        }
        // The log is canonical and already durable. Update memory before any
        // disposable projection write; a cache failure cannot hide a receipt.
        state.events = combined;
        state.projected = projected;
        state.valid_bytes += bytes.len() as u64;
        state.incomplete_tail = false;
        state.fingerprint = file_fingerprint(&path)?;
        state.cache_dirty = true;
        self.write_projections(&state.projected)?;
        state.cache_dirty = false;
        Ok(())
    }
    fn write_projections(&self, projected: &Value) -> Result<()> {
        for (key, filename) in PROJECTIONS {
            let path = self.directory.join(filename);
            existing_private_file(&path)?;
            if projected[key].is_null() {
                match fs::remove_file(&path) {
                    Ok(()) => directory_sync(&self.directory)?,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                    Err(e) => return Err(e.into()),
                }
            } else {
                let mut bytes = serde_json::to_vec(&projected[key])?;
                bytes.push(b'\n');
                atomic_write(&path, &bytes)?;
            }
        }
        Ok(())
    }
    /// Explicit offline recovery validates canonical bytes and repairs caches.
    /// It also clears a failed-write poison; ordinary reads never do disk repair.
    pub fn recover(&self) -> Result<Value> {
        let mut state = self.guard()?;
        self.ensure_lock()?;
        *state = Self::read_log(&self.directory)?;
        self.write_projections(&state.projected)?;
        state.cache_dirty = false;
        Ok(state.projected.clone())
    }
}
