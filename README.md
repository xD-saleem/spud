# 🥔 Spud

**A fast, lightweight JSON viewer built to handle massive files. No small potatoes here.**

Spud is a performance-focused JSON viewer designed to make exploring large JSON files fast and effortless. Built with Rust and Qt/QML, it aims to deliver a responsive experience without getting mashed under the weight of huge datasets.

I originally wrote a similar application in C++, but wanted to explore something different. Spud gave me the opportunity to experiment with Rust and its interoperability with Qt through CXX-Qt, while building something practical along the way.

Whether you're inspecting a tiny configuration file or digging through gigabytes of JSON, Spud is ready to tackle the lot.

**Big files. Small footprint. Pure potato power.**

## 🚀 Performance

Performance is at the heart of Spud. We don't believe opening a JSON file should feel like waiting for potatoes to grow.

Large JSON files shouldn't bring your machine to a crawl. Spud is designed with efficiency in mind, using memory-mapped files and on-demand node discovery to explore massive datasets without eagerly building the entire JSON tree in memory.

**Tested with a 50GB JSON file.**

I successfully opened and read a 50GB file on a ThinkPad X201 running Arch Linux.

That's an old machine handling a seriously massive file. Not bad for a little potato.

### 🧠 Under the Hood

Spud takes a different approach to handling JSON:

- **Memory mapping** – Uses `mmap` to access file contents without copying the entire file into an application-managed buffer.
- **Lazy node discovery** – Discovers the children of objects and arrays when they're expanded, rather than building the entire JSON tree upfront.
- **Byte offsets** – Nodes reference positions in the original file, allowing keys and values to be accessed directly.
- **Efficient matching** – Uses Aho-Corasick for case-insensitive keyword searches and byte-oriented matching for case-sensitive searches.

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
- [QML](https://doc.qt.io/qt-6/qmlapplications.html) – User interface.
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

Build the application:

```bash
cargo build --release
```

Run the tests:

```bash
cargo test
```

## 🖥️ Tested On

| Hardware      | Operating System | Result                             |
| ------------- | ---------------- | ---------------------------------- |
| ThinkPad X201 | Arch Linux       | Successfully read a 50GB JSON file |

If that isn't a potato-powered machine, I don't know what is.

## 📄 License

Spud is licensed under the [MIT License](LICENSE).

---

**Made with 🥔 and a questionable amount of potato enthusiasm by slim.**

*Stay starchy.*

