# Differential testing — rs-compute vs compute/*.py

Each Rust binary speaks a JSONL op protocol on stdin (one JSON result per
op on stdout). The Python drivers in `drivers/` implement the SAME protocol
against the original Python modules. `run_differential.py` feeds the corpora
in `corpus/` to both sides and compares parsed-JSON outputs line by line.

## Method

- `corpus/gen_corpus.py` generates the op streams (seeded, deterministic)
  plus the prompts `verify_disk_index` fixture tree.
- `run_differential.py` runs python-driver and rust-binary per unit on the
  same corpus and diffs. Exit 0 iff every op matches on every unit.
- Floats are compared as parsed JSON numbers (rendering-independent).

## Deliberate normalizations (documented, not hidden)

1. **KeyError messages**: Python `str(KeyError("msg"))` wraps the message in
   quotes. Drivers emit `exc.args[0]` (the raw message); the Rust bins emit
   the raw message. Compared raw-to-raw.
2. **`verify_disk_index` OS errors**: Python embeds `OSError` text
   (`[Errno 2] ...`) in "disk index unreadable: ..." and "unreadable (...)".
   Both sides normalize these to `<OSERR>` — OS text is platform, not logic.
3. **Pin-version ties**: distinct version strings with equal numeric keys
   (e.g. "01" vs "1") resolve by insertion order in Python; excluded from the
   corpus (Rust sorts deterministically). Documented in `prompts.rs`.
4. **`set_rpm_limit`/`_now`**: the Python module reads the wall clock in
   `set_rpm_limit`; the driver patches `gemini_rpm._now` per-op, and the Rust
   bin takes `now` per-op — both deterministic.

## Known implementation caveat (proven, not assumed)

**serde_json's float parser is not correctly rounded.** Proven 2026-10-10:
parsing `"7273.0009999999975"` gives bits `...748` under serde_json vs
`...749` under Python `json` and Rust std `str::parse` (1 ulp low).
`gemini-rpm-rs` therefore extracts the raw `now` literal and parses it with
Rust std. Production `now` comes from the OS clock as f64 (never via JSON
decimals); state files round-trip within one implementation. See the
`extract_now` doc comment in `src/bin/gemini-rpm-rs.rs`.
