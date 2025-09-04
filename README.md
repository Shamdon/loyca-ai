# Loyca.ai 🤖

**Your AI companion for intelligent screen analysis and contextual assistance**

Loyca.ai is a powerful desktop application that combines AI-powered screen capture with an intelligent floating avatar assistant. Built with Tauri, SvelteKit, and Rust, it provides seamless integration between your workflow and AI analysis.

## ✨ Features

### 🖼️ Smart Screenshot Analysis
- **Full Screen & Window Capture**: Take screenshots of your entire screen or just the active window
- **Automatic Analysis**: AI automatically analyzes captured content to understand context and user intent
- **Auto-Screenshot Mode**: Continuously monitor and capture active windows at customizable intervals (1-20 seconds)
- **Window Context Tracking**: Automatically detects and stores information about active applications

### 🎭 Floating Avatar Assistant
- **Always-on-top Avatar**: A floating AI assistant that stays visible across all your applications
- **Interactive Chat Interface**: Click the avatar to show/hide the chat interface
- **Streaming Responses**: Real-time AI responses with markdown support and syntax highlighting
- **Contextual Awareness**: AI understands your current screen context for more relevant assistance

### 🔧 Flexible AI Integration
- **Multiple AI Providers**: Support for OpenRouter and OpenAI-compatible APIs
- **Custom Models**: Configure any vision-capable AI model (default: Baidu ERNIE-4.5-VL)
- **Streaming Chat**: Real-time conversation with your AI assistant
- **Custom Prompts**: Send personalized queries with screen context

### 🛠️ Technical Features
- **Cross-platform**: Native desktop app for Windows, macOS, and Linux
- **Local Database**: Stores window activity and screenshots locally with SQLite
- **Global Shortcuts**: Quick access via system-wide keyboard shortcuts
- **Privacy-focused**: All data stays on your device unless explicitly shared with AI providers

## 🚀 Quick Start

### Prerequisites
- **Node.js** (v18 or higher) and **pnpm**
- **Rust** toolchain for building Tauri applications

### Installation

1. **Clone the repository**
   ```bash
   git clone https://github.com/vokturz/loyca-ai.git
   cd loyca-ai
   ```

2. **Install dependencies**
   ```bash
   pnpm install
   ```

3. **Set up your AI provider**
   - Get an API key from [OpenRouter](https://openrouter.ai) or your preferred OpenAI-compatible provider
   - Configure your credentials in the app settings

4. **Run the development server**
   ```bash
   pnpm tauri dev
   ```

### Building for Production

```bash
pnpm tauri build
```

## ⚙️ Configuration

When you first launch Loyca.ai, configure your AI provider:

1. **Provider**: Choose between OpenRouter or OpenAI-compatible
2. **API Key**: Enter your provider's API key
3. **Model**: Specify your preferred vision model (e.g., `qwen/qwen2.5-vl-7b`)
4. **Auto-Screenshot**: Enable automatic window monitoring
5. **Screenshot Delay**: Set interval for automatic captures (1-20 seconds)

## 🎯 Use Cases

- **Development Workflow**: Get AI assistance while coding, with automatic context from your IDE
- **Research & Analysis**: Capture and analyze content from web pages, documents, or applications
- **Productivity Enhancement**: Continuous AI companion that understands your current work context
- **Screen Content Analysis**: Automatically analyze and categorize your digital activities
- **Customer Support**: Quick AI assistance while working with support tools or documentation

## 🏗️ Architecture

- **Frontend**: SvelteKit 5 with TypeScript and TailwindCSS
- **Backend**: Rust with Tauri for native system integration
- **UI Components**: Custom components built with Bits UI and Lucide icons
- **Database**: SQLite for local data storage
- **AI Integration**: RESTful API calls with streaming support
- **Screen Capture**: Native OS-level screenshot capabilities

## 🔒 Privacy & Security

- **Local-first**: All screenshots and activity data stored locally
- **Secure Storage**: API keys encrypted and stored securely
- **No Telemetry**: No usage data sent to external servers
- **Transparent**: Full control over what data is shared with AI providers

## 🛠️ Development

### Project Structure
```
loyca-ai/
├── src/                 # SvelteKit frontend
├── src-tauri/          # Rust backend
├── static/             # Static assets
└── build/              # Production build
```

### Key Technologies
- **Tauri 2.0**: Native app framework
- **SvelteKit 5**: Modern web framework with runes
- **TailwindCSS 4**: Utility-first styling
- **TypeScript**: Type-safe development
- **SQLite**: Local database
- **Screenshots**: Cross-platform screen capture

## 📝 License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## 🤝 Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

## 🐛 Issues & Support

If you encounter any issues or have questions, please [open an issue](https://github.com/your-username/loyca-ai/issues) on GitHub.

---

**Loyca.ai** - Bringing AI assistance directly to your workflow, one screenshot at a time. 🚀
