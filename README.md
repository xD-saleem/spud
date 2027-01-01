# 🥔 Spud

**A fast, lightweight JSON and JSONL/NDJSON viewer built to handle massive files. No small potatoes here.**

Spud is a performance-focused JSON viewer designed to make exploring large JSON files fast and effortless. Built with Rust and Qt/QML, it aims to deliver a responsive experience without getting mashed under the weight of huge datasets.

I wrote the [original version of Spud in C++](https://github.com/xD-saleem/spud-cpp). Spud gave me the opportunity to experiment with Rust and its interoperability with Qt through CXX-Qt, while building something practical along the way.

Whether you're inspecting a tiny configuration file or digging through gigabytes of JSON, Spud is ready to tackle the lot.

**Big files. Small footprint. Pure potato power.**

## 🚀 Performance

Performance is at the heart of Spud. We don't believe opening a JSON file should feel like waiting for potatoes to grow.

I built Spud on a ThinkPad X201 running Arch Linux. On that same laptop, Spud opened a **3 GB JSON file in under 8 seconds**. On a MacBook Pro with an M1 Pro chip running Asahi Linux, Spud opened a 3 GB JSON file in **3.18 seconds**.

I also opened and read a **50 GB JSON file** on the X201 while Spud used **less than 5 MB of RAM**.

How did that little potato handle 50 GB? Spud memory-maps the file, so the operating system loads pages into RAM as needed. Spud uses memory for indexing and display, but it never needs to allocate another 50 GB for a copy of the file.

### 🧠 Under the Hood

Spud takes a different approach to handling JSON:

- **Memory mapping** – Reads directly from the file instead of loading a full copy into RAM.
- **Progressive indexing** – Scans in background workers and publishes sparse checkpoints.
- **SIMD scanning** – Uses SSE2 on x86-64 with a portable fallback on other architectures.
- **Virtual rows** – Fetches only the current viewport; expanding or scrolling does not create a model row for every element.
- **Background search** – Uses Aho-Corasick with parallel matching, and reveals only the ancestors of a result.
- **Formatted and raw views** – Generate visible lines on demand from the same engine.

Less loading, less overhead, more digging.

## ✨ Features

- **Performance-focused** – Designed for fast and efficient JSON viewing.
- **Large file support** – Built to handle exceptionally large JSON files.
- **Memory mapped** – Access file contents without creating another full-size copy.
- **Lazy loading** – Explore nested JSON structures as you expand them.
- **Background search** – Find what you're looking for without bringing the UI to a standstill.
- **Lightweight** – Written in Rust with a Qt/QML interface.
- **Responsive experience** – Keep exploring without unnecessarily building the entire JSON structure upfront.

## 🛠️ Built With

- [Rust](https://www.rust-lang.org/) – Performance and memory-efficient processing.
- [Qt](https://www.qt.io/) – Application framework.
- [CXX-Qt](https://github.com/KDAB/cxx-qt) – Connecting Rust and Qt.

## 📦 Installation

Ready to get your hands on some Spud?

See the [Releases](https://github.com/xD-saleem/spud/releases) page for available downloads.

Pick your platform, grab a potato, and get digging.

## 🏗️ Building From Source

Spud uses Cargo for its Rust build system.

Clone the repository:

```bash
git clone https://github.com/xD-saleem/spud.git
cd spud
```

Install Rust 1.95 or newer and Qt 6.8 or newer, including the Qt Base and Declarative development packages. On Fedora:

```bash
sudo dnf install gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel
cargo build --release
```

On Arch Linux:

```bash
sudo pacman -S --needed base-devel qt6-base qt6-declarative
cargo build --release
```

Run the application:

```bash
cargo run --release
cargo run --release -- path/to/file.json
```

If your graphics driver cannot initialize a Qt Quick GPU backend, Spud can use software rendering:

```bash
QT_QUICK_BACKEND=software cargo run --release
```

Run the parser and viewport tests without Qt installed:

```bash
cargo test --no-default-features --lib
```

With Qt installed, run the entire test suite:

```bash
cargo test
```

### Source layout

- `src/json_viewer_engine/` — the uploaded Rust engine, with indexing, syntax, navigation, search, storage and session modules.
- `src/gui_handler/` — Qt-independent viewport and selection state, and the existing recent-file history.
- `src/qobject.rs` — CXX-Qt list model and Qt-facing commands.
- `qml/main.qml` — the Spud-GUI design implemented in QML.
- `tests/testdata/` — the uploaded parser test data.


## 🖥️ Tested On

| Hardware              | Operating System | Time to open a 3 GB JSON file |
| --------------------- | ---------------- | ----------------------------- |
| ThinkPad X201         | Arch Linux       | Under 8 seconds               |
| MacBook Pro (M1 Pro)  | Asahi Linux      | 3.18 seconds                  |

On the ThinkPad X201, Spud also read a **50 GB JSON file** using **less than 5 MB of RAM**.

If that isn't a potato-powered machine, I don't know what is.

## 📄 License

Spud is licensed under the [MIT License](LICENSE).

---

**Made with 🥔 and a questionable amount of potato enthusiasm by slim.**

*Stay starchy.*

