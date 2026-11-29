# Dependency and Integration Model

Two graphs matter and they are different:

* the **build graph** — which crate may compile against which;
* the **integration graph** — which products embed the runtime, and how.

Both are shown below. Diagrams are Mermaid; they render on GitHub and in most
Markdown viewers.

## 1. Build graph (crate dependencies)

```mermaid
flowchart TD
    abi["moonln-abi<br/>C facade · tier 1"]
    host["moonln-host<br/>Rust embedding · tier 2"]
    dbg["moonln-debug<br/>tier 2"]
    cli["moonln-cli<br/>tier 3"]
    vm["moonln-vm<br/>interpreter"]
    aot["moonln-aot<br/>AOT compiler"]
    jit["moonln-jit<br/>deferred · phase 7"]
    loader["moonln-loader<br/>packages + linking"]
    code["moonln-code<br/>MoIR + verifier"]
    svc["moonln-services<br/>capabilities + schedulers"]
    core["moonln-core<br/>values · heap · GC · handles"]
    types["moonln-abi-types<br/>POD layout · tier 1"]
    std["Rust std only"]

    abi --> host
    abi --> types
    host --> vm
    host --> loader
    host --> svc
    host --> dbg
    host -.->|feature = jit| jit
    cli --> host
    vm --> code
    vm --> core
    aot --> code
    aot --> core
    jit --> vm
    jit --> aot
    loader --> code
    loader --> core
    code --> core
    code --> types
    svc --> core
    core --> types
    core --> std

    classDef stable fill:#e8f4ea,stroke:#2f7d32
    classDef deferred fill:#f4f0e8,stroke:#8d6e63,stroke-dasharray: 4 3
    class types,abi stable
    class jit deferred
```

Invariants, each checkable mechanically:

| Invariant | Check |
| --- | --- |
| No cycles | Workspace graph is a DAG. |
| `moonln-core` closure = `{moonln-abi-types, std}` | Dependency allow-list test. |
| No crate below `moonln-host` depends on `moonln-host` | Upward-edge test. |
| `moonln-jit` is reachable only through a disabled-by-default feature | `cargo tree` assertion in CI. |
| No crate depends on a .NET or framework crate | Name-prefix and path checks. |

## 2. Integration graph (products)

```mermaid
flowchart TB
    subgraph prod["Luna Productions ecosystem"]
        luna["Luna Script compiler<br/>+ derivatives (Web, Core, community)"]
        tool["Moon Tool"]
        playgame["Moon PlayGame"]
        app["MoonApp"]
        netmoon[".NetMoon"]
    end

    runtime["MoonLn runtime<br/>(this repository)"]
    other["Other languages<br/>(via .NET interop)"]
    dotnet[".NET runtime<br/>(optional, external)"]

    luna -->|"verified MoIR modules"| runtime
    tool -->|"CLI / debug protocol"| runtime
    playgame -->|"Rust host API"| runtime
    app -->|"Rust host API"| runtime
    netmoon -->|"C ABI"| runtime
    netmoon -->|"hosts / is hosted by"| dotnet
    other --> netmoon

    netmoon -.->|"optional edge:<br/>absent for pure Luna apps"| runtime
```

The dashed edge is the whole point of `C-08`: it can be removed and everything
else still works. A Luna Script game built with PlayGame links the runtime and
the framework, and no .NET assembly is loaded.

## 3. Forbidden dependencies

| From | Must never depend on | Why |
| --- | --- | --- |
| `moonln-core` | Anything except `moonln-abi-types` and `std` | Core purity (B2). |
| `moonln-code` | `moonln-vm`, `moonln-aot`, `moonln-loader`, `moonln-services` | IR must not know its consumers. |
| `moonln-vm` / `moonln-aot` | Each other (except via the engine trait in `moonln-host`) | Prevents engine coupling. |
| Any L1–L4 crate | `moonln-host`, `moonln-abi`, `moonln-debug`, `moonln-cli` | Upward edges. |
| Any Rust crate | `bindings/csharp`, `moonln-netmoon` | .NET optionality (`D-01`). |
| Any crate | A framework crate (PlayGame, MoonApp, Moon Tool) | Runtime must not know products. |
| `moonln-services` | A GUI, windowing, or graphics crate | Not a runtime concern. |

## 4. Call paths

### 4.1 Rust host embeds the runtime (PlayGame, MoonApp)

```
framework → moonln-host::Runtime::builder()
          → Context::new(grants)
          → Context::load(program)      // loader → verifier → engine
          → Context::call(entry)        // engine executes, services mediate I/O
```

Zero ABI hops: the framework calls Rust directly. The C ABI exists for other
languages, not for in-tree Rust consumers.

### 4.2 C or C# host embeds the runtime (.NetMoon, third-party)

```
host → moonln_runtime_create(&cfg, &rt)      // ABI version checked here
     → moonln_context_create(rt, &grants, &ctx)
     → moonln_program_load(ctx, path, &program)
     → moonln_function_call(ctx, fn, args, &result)
     → moonln_context_destroy(ctx); moonln_runtime_destroy(rt)
```

Every call validates arguments, converts handles, catches panics, and returns a
stable error code. No pointer to a Rust type ever crosses.

### 4.3 .NET hosts a Context (.NetMoon direction A)

`MoonLn.Runtime` (C#) wraps the C ABI; guest calls into .NET arrive as
capability invocations (`dotnet.invoke`) that the bridge dispatches to managed
delegates. The bridge owns a handle table for managed objects so the GC can move
them freely.

### 4.4 MoonLn calls .NET (.NetMoon direction B)

A guest module declares the `dotnet.host` capability; the host registers a
provider that loads the .NET runtime through `hostfxr`/`nethost`, resolves types
and marshals calls. Nothing is loaded until a module actually requests the
capability, and nothing is linked at build time.

`[OPEN O-10]` Which direction is primary is undecided; both are designed for,
only one needs to ship first.

### 4.5 Browser target

```
Luna Script → MoIR → moonln-aot (wasm32) → .wasm module + capability shims
                                          → JS/TS host or WASI host
```

The browser profile has no filesystem, no threads by default, and a virtualised
clock unless the host provides real time. This is a target profile of the same
runtime, not a separate implementation. `[OPEN O-06]`

## 5. Startup and shutdown sequences

| Phase | What happens | Failure mode |
| --- | --- | --- |
| Runtime creation | Host registers capability providers, tracing sinks; ABI version negotiated | `MOONLN_E_ABI_MISMATCH` |
| Context creation | Heap allocated, scheduler chosen, grants validated against registered providers | `MOONLN_E_UNKNOWN_CAPABILITY` |
| Load | Container parsed, modules decoded and verified, imports resolved by content hash | `MOONLN_E_VERIFY`, `MOONLN_E_MISSING_DEP` |
| Instantiate | Globals allocated, entry points bound, capability requests cross-checked with grants | `MOONLN_E_CAPABILITY_DENIED` |
| Execute | Engine runs; faults become traps with a module/IR location | Trap → defined error |
| Shutdown | Tasks cancelled and joined, finalisers/weak handles processed, heaps freed, providers unregistered | Leak checks in debug builds |

Shutdown is part of the contract: a runtime that cannot be destroyed cleanly
cannot be embedded in an editor, a test runner, or a server that reloads
tenants.

## 6. Enforcement

Not aspirational — each rule needs a mechanism. Phase 1 and Phase 2 deliverables:

| Mechanism | Tool | Failure |
| --- | --- | --- |
| DAG + forbidden edges | `cargo metadata` post-processing script in CI | Build fails with the offending edge. |
| Core purity | Allow-list check on `moonln-core`'s resolved dependency set | Build fails. |
| .NET-free path | CI job on an image with no .NET SDK; `cargo build --no-default-features` and a full test run | Build fails. |
| JIT off by default | `cargo tree` assertion + a test that the feature is absent from the default set | Build fails. |
| Exported symbol surface | Compare `nm`/`dumpbin` output to a checked-in symbol list | Build fails; update `moonln.h` deliberately. |
| Dependency hygiene | `cargo-deny` (licences, advisories, duplicate versions, banned crates) | Build fails. |

These checks are themselves small, testable code. They belong in Phase 1 so the
architecture does not rely on reviewer memory.
