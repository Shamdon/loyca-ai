# Loyca.ai 🤖

**An intelligent desktop AI assistant with contextual awareness and adaptive behavior**

Loyca.ai is a sophisticated desktop application that combines advanced AI capabilities with intelligent screen analysis and contextual understanding. Built with Tauri 2.0, SvelteKit 5, and Rust, it features a dual-window architecture with a floating avatar assistant and comprehensive AI-powered workflow analysis.

## 🏗️ Architecture Overview

### Dual-Window System
- **Main Configuration Window**: Full-featured control panel for settings, testing, and analytics
- **Floating Avatar Window**: Always-on-top AI assistant with dynamic chat interface

### Core Technologies
- **Frontend**: SvelteKit 5 with TypeScript and TailwindCSS 4
- **Backend**: Rust with Tauri 2.0 framework
- **Database**: SQLite with local-first data storage
- **AI Integration**: OpenRouter and OpenAI-compatible APIs
- **ML Components**: Contextual bandit system with embedding-based decision making

## ✨ Advanced Features

### 🧠 Contextual Bandit System
- **Adaptive AI Assistance**: Machine learning system that learns when to provide help
- **Multi-Armed Bandit Algorithm**: Intelligently balances exploration vs exploitation
- **Contextual Decision Making**: Uses user state, app context, and temporal patterns
- **Embedding-Based Context**: 384-dimensional user intention embeddings for precise context understanding

### 🎯 User Intention Analysis
- **Behavioral Pattern Detection**: Automatically analyzes user workflow transitions
- **Semantic Understanding**: Uses text embeddings for intention similarity matching
- **Temporal Context Awareness**: Considers time-of-day patterns in user behavior
- **Jaccard Similarity Matching**: Keyword-based context correlation with configurable thresholds

### 🖼️ Intelligent Screenshot System
- **Multi-Mode Capture**: Full-screen and active window screenshot capabilities
- **Automatic Analysis**: AI-powered content categorization and keyword extraction
- **Background Monitoring**: Configurable automatic screenshot intervals (1-20 seconds)
- **Window Context Tracking**: Cross-platform active application detection and metadata storage

### 🎭 Floating Avatar Assistant
- **Dynamic Interface**: Expandable chat cloud with markdown and syntax highlighting
- **Streaming Responses**: Real-time AI conversation with tool call visualization
- **Contextual Notifications**: Smart notification system with user response handling
- **Adaptive Window Sizing**: Dynamic resizing based on content and interaction state

### 🔧 Embedding & Similarity Services
- **Local Embedding Generation**: Sentence-Transformers integration (all-MiniLM-L6-v2)
- **Semantic Search**: Text similarity computation with configurable thresholds
- **Vector Storage**: SQLite-vec integration for efficient similarity queries
- **Multi-Modal Context**: Combines text and visual context for comprehensive understanding

### 🛠️ MCP (Model Context Protocol) Integration
- **External Tool Support**: Configurable MCP server management
- **Dynamic Tool Loading**: Runtime tool discovery and integration
- **Process Management**: Automatic server lifecycle management
- **Configuration Persistence**: JSON-based server configuration storage

## 🚀 Quick Start

### Prerequisites
- **Node.js** v18+ and **pnpm**
- **Rust** toolchain (latest stable)
- **Platform-specific dependencies**:
  - **Linux**: X11/Wayland development libraries
  - **Windows**: Windows SDK
  - **macOS**: Xcode command line tools

### Installation

1. **Clone and setup**
   ```bash
   git clone https://github.com/vokturz/loyca-ai.git
   cd loyca-ai
   pnpm install
   ```

2. **Configure AI provider**
   - Obtain API key from [OpenRouter](https://openrouter.ai) or OpenAI-compatible provider
   - Default model: Vision-capable model (e.g., `qwen/qwen2.5-vl-7b`)

3. **Development**
   ```bash
   pnpm tauri dev
   ```

4. **Production build**
   ```bash
   pnpm tauri build
   ```

## ⚙️ Configuration

### Core Settings
- **AI Provider**: OpenRouter or OpenAI-compatible endpoint
- **Model Selection**: Any vision-capable model
- **Background Tasks**: Toggle automatic analysis
- **Screenshot Intervals**: 1-20 second capture frequency
- **Intention Analysis**: Configurable analysis intervals (minutes)

### Advanced Configuration
- **Embedding Service**: Local text similarity processing
- **Contextual Bandit**: ML-based assistance decision system
- **MCP Servers**: External tool integration management
- **Database Settings**: Local SQLite configuration

## 🔬 Technical Deep Dive

### Background Task System
```rust
// Automatic screenshot analysis
start_automatic_screenshots(app_handle, interval_seconds)

// User intention monitoring  
start_automatic_intention_analysis(app_handle, interval_minutes)
```

### Contextual Bandit Features
- **Multi-dimensional Context**: User state, app category, time patterns
- **Feature Engineering**: One-hot encoding with embedding integration
- **Thompson Sampling**: Bayesian bandit algorithm implementation
- **Reward Learning**: User feedback integration for model improvement

### Embedding Pipeline
- **Model**: sentence-transformers/all-MiniLM-L6-v2 (384d)
- **Local Processing**: No external API dependencies
- **Similarity Metrics**: Cosine similarity with configurable thresholds
- **Storage**: Efficient vector storage with SQLite-vec

### Window Management
- **Cross-Platform**: Native OS integration for window detection
- **Process Tracking**: PID-based application monitoring  
- **Metadata Extraction**: Title, process name, and context information
- **Privacy-Preserving**: Local-only window activity tracking

## 📊 Analytics & Monitoring

### Bandit Statistics
- **Performance Metrics**: Arm selection frequency and effectiveness
- **Context Analysis**: Feature importance and decision patterns
- **Reward Tracking**: User satisfaction and assistance relevance

### Background Task Status
- **Real-time Monitoring**: Task execution status and health
- **Performance Metrics**: Screenshot frequency and analysis success rates
- **Error Tracking**: Detailed logging and error recovery

## 🔒 Privacy & Security

### Local-First Architecture
- **No Cloud Dependencies**: All processing happens locally
- **Encrypted Storage**: Secure API key storage
- **Data Sovereignty**: Complete user control over all data
- **Transparent Operations**: Open-source with auditable code

### Security Features
- **Sandboxed Execution**: Tauri security model
- **Minimal Permissions**: Principle of least privilege
- **Secure Communication**: Encrypted inter-process communication
- **No Telemetry**: Zero data collection or external reporting

## 📁 Project Structure

```
loyca-ai/
├── src/                          # SvelteKit 5 frontend
│   ├── routes/                   # Page routing
│   │   ├── +page.svelte         # Main configuration interface
│   │   └── avatar/              # Floating avatar interface
│   └── lib/                     # Shared components and utilities
├── src-tauri/                   # Rust backend
│   ├── src/
│   │   ├── contextual_bandit/   # ML bandit system
│   │   ├── embedding/           # Text similarity service
│   │   ├── llm/                # AI model integration
│   │   ├── sql/                # Database operations
│   │   └── window_manager.rs   # OS window detection
│   └── tauri.conf.json         # Tauri configuration
└── static/                     # Static assets and icons
```

## 🤝 Contributing

We welcome contributions! Key areas for development:
- **New Bandit Algorithms**: Alternative ML approaches
- **Embedding Models**: Additional text similarity models  
- **MCP Integrations**: New tool and service integrations
- **Platform Support**: Enhanced cross-platform capabilities

## 📝 License

MIT License - see [LICENSE](LICENSE) for details.

## 🐛 Issues & Support

Report issues on [GitHub Issues](https://github.com/vokturz/loyca-ai/issues)

---

**Loyca.ai** - Intelligent, adaptive, and privacy-preserving AI assistance for your desktop workflow. 🚀