var carouselItems = [
  { title: '播放主界面', copy: 'Rust 原生引擎驱动，专辑封面主色动态主题与频谱实时可视化。' },
  { title: 'iPhone Duo 双屏演示', copy: '展开呈现宽屏歌词与黑胶唱片，合上保留便捷操控与右侧导航。' },
  { title: '10 段均衡器与音效', copy: '参数 EQ、低音增强、环绕声模拟，调出你的声音。' },
  { title: '频谱可视化', copy: 'FFT 实时频谱与动态背景随音频律动。' },
  { title: '下载管理', copy: '暂停 / 恢复 / 批量操作，实时进度追踪。' },
  { title: '插件管理', copy: '安装列表插件与音源插件，配置并测试连接，随时切换在线来源。' }
];
var releasesUrl = 'https://github.com/Mio888888/Mio-Music/releases/latest';
var fallbackVersion = 'v0.1.0';
// 注意：github.com 上的 release 资源（含 latest.json）不返回 CORS 头，
// 浏览器无法跨源读取。因此这里只保留支持 CORS 的源：
//   - jsDelivr GitHub Raw 镜像（仓库分支中的 latest.json）
//   - raw.githubusercontent 镜像
//   - GitHub API 兜底（api.github.com 返回 CORS 头）
var latestJsonUrls = [
  'https://cdn.jsdelivr.net/gh/Mio888888/Mio-Music@main/latest.json',
  'https://raw.githubusercontent.com/Mio888888/Mio-Music/main/latest.json'
];
// GitHub 加速地址：在原始 github.com 链接前加前缀即可下载（前缀 + 完整原始链接）。
// 都是第三方公益代理，随时可能失效，所以下载前会让访问者现场测速并挑最快的；
// 失效的只需在这里删改，不影响其他逻辑。空前缀表示直连 GitHub。
var githubMirrors = [
  { id: 'direct', name: 'GitHub 直连', nameEn: 'GitHub direct', prefix: '' },
  { id: 'gh-proxy', name: 'gh-proxy.com', prefix: 'https://gh-proxy.com/' },
  { id: 'ghfast', name: 'ghfast.top', prefix: 'https://ghfast.top/' },
  { id: 'ghm', name: 'ghm.078465.xyz', prefix: 'https://ghm.078465.xyz/' },
  { id: 'idayer', name: 'gh.idayer.com', prefix: 'https://gh.idayer.com/' },
  { id: 'imciel', name: 'ghproxy.imciel.com', prefix: 'https://ghproxy.imciel.com/' }
];
// 测速用的小文件（约 7 KB），和安装包走同一条 github.com 通道。
var mirrorProbeUrl = 'https://github.com/Mio888888/Mio-Music/releases/latest/download/latest.json';
var latestReleaseApi = 'https://api.github.com/repos/Mio888888/Mio-Music/releases/latest';
var osLabels = { mac: 'macOS', windows: 'Windows', linux: 'Linux', unknown: '未知系统' };
var platformPriority = {
  mac: ['darwin-aarch64', 'darwin-aarch64-app', 'darwin-x86_64', 'darwin-x86_64-app'],
  windows: ['windows-x86_64', 'windows-x86_64-nsis', 'windows-x86_64-msi'],
  linux: ['linux-x86_64', 'linux-x86_64-appimage', 'linux-x86_64-deb', 'linux-x86_64-rpm']
};
var assetMatchers = {
  mac: [/\.dmg$/i, /\.app\.tar\.gz$/i],
  windows: [/\.exe$/i, /\.msi$/i],
  linux: [/\.AppImage$/i, /\.deb$/i, /\.rpm$/i]
};
var zhMeta = {
  title: 'Mio Music - 原生高保真桌面音乐播放器',
  description: 'Mio Music，基于 Rust + GPUI 的跨平台桌面音乐播放器。Rust 原生音频引擎、10 段均衡器、Apple Music 风格歌词与插件多音源，一个桌面应用全搞定。',
  ogTitle: 'Mio Music - 原生高保真桌面音乐播放器',
  ogDescription: 'Rust 原生引擎、10 段均衡器、Apple Music 风格歌词、插件多音源，数据优先留在本机。',
  ogLocale: 'zh_CN'
};
var i18n = {
  en: {
    title: 'Mio Music - Native Hi-Fi Desktop Music Player',
    metaDescription: 'Mio Music is a cross-platform desktop music player built with Rust and GPUI. Native Rust audio engine, 10-band EQ, Apple Music-style lyrics, and plugin-based music sources in one app.',
    ogTitle: 'Mio Music - Native Hi-Fi Desktop Music Player',
    ogDescription: 'Native Rust engine, 10-band EQ, Apple Music-style lyrics, and plugin music sources, with data kept local by default.',
    ogLocale: 'en_US',
    osLabels: { mac: 'macOS', windows: 'Windows', linux: 'Linux', unknown: 'Unknown system' },
    carouselItems: [
      { title: 'Main Player', copy: 'Driven by the native Rust engine, with album-art dynamic theming and real-time spectrum.' },
      { title: 'iPhone Duo · Folded & Unfolded', copy: 'Wide-screen lyrics and vinyl visuals when unfolded; compact playback controls and right-side navigation when folded.' },
      { title: '10-band EQ & Effects', copy: 'Parametric EQ, bass boost, and surround simulation to tune your sound.' },
      { title: 'Spectrum Visualizer', copy: 'Real-time FFT spectrum and the animated background react to the audio.' },
      { title: 'Download Manager', copy: 'Pause / resume / batch operations with live progress tracking.' },
      { title: 'Plugin Manager', copy: 'Install list and source plugins, configure and test connections, and switch online sources at any time.' }
    ],
    text: {
      'Mio Music - 原生高保真桌面音乐播放器': 'Mio Music - Native Hi-Fi Desktop Music Player',
      '能力': 'Features',
      '聆听流程': 'Listening Flow',
      '架构': 'Architecture',
      '隐私': 'Privacy',
      '插件': 'Plugins',
      '文档': 'Docs',
      '插件开发': 'Plugin Dev',
      '下载': 'Download',
      '免费下载': 'Free Download',
      '开源免费 · 本地优先 · 跨平台': 'Open source · Local-first · Cross-platform',
      '原生高保真桌面音乐播放器': 'Native Hi-Fi Desktop Music Player',
      '使用 Rust 与 GPUI 原生构建，界面与音频引擎均为原生 Rust。Rust 原生音频引擎、10 段均衡器、Apple Music 风格动态歌词，通过插件接入多音乐源，无需部署中心服务。': 'Built natively with Rust and GPUI, with both the UI and the audio engine in native Rust. Native Rust audio engine, 10-band EQ, Apple Music-style lyrics, and plugin-based music sources — no central service required.',
      '免费下载桌面版 →': 'Download Desktop →',
      '查看源码': 'View Source',
      '当前版本': 'Current Version',
      '支持格式': 'Formats',
      '本地数据': 'Local Data',
      '产品截图轮播': 'Product Screenshot Carousel',
      '播放主界面': 'Main Player',
      'Rust 原生引擎驱动，专辑封面主色动态主题与频谱实时可视化。': 'Driven by the native Rust engine, with album-art dynamic theming and real-time spectrum.',
      '音乐播放器够多，但音质与体验总差一口气': 'Music players are everywhere. Sound quality and experience still fall short.',
      '网页播放器压缩音质、歌词只能逐行、音源被锁死在单一平台。Mio Music 用 Rust 原生引擎与插件架构把它们一次解决。': 'Web players compress audio, lyrics only scroll line by line, and sources stay locked to one platform. Mio Music solves all of it with a native Rust engine and a plugin architecture.',
      '痛点': 'Pain point',
      '"网页播放器压缩音质，没有均衡器"': '"Web players compress audio with no equalizer."',
      'Rust 原生音频引擎 + 10 段参数均衡器 + 低音增强 / 环绕声': 'Native Rust audio engine + 10-band parametric EQ + bass boost / surround.',
      '"歌词只能逐行滚动，也没有翻译"': '"Lyrics only scroll line by line, with no translations."',
      'LRC / YRC / QRC / TTML 多格式 + 翻译合并 + Apple Music 风格动态歌词': 'LRC / YRC / QRC / TTML formats + merged translations + Apple Music-style lyrics.',
      '"音源被锁死在单一平台"': '"Music sources stay locked to one platform."',
      '插件系统 + Subsonic 自托管 + 本地音乐库扫描': 'Plugin system + Subsonic self-hosting + local library scanning.',
      '一站式音乐能力': 'All-in-one Music Capabilities',
      '从原生音频引擎到动态歌词，从插件音源到加密备份，覆盖桌面音乐播放的高频场景。': 'From the native audio engine to dynamic lyrics, from plugin sources to encrypted backup, Mio Music covers common desktop music scenarios.',
      '原生音频引擎': 'Native Audio Engine',
      'Rodio + cpal + Symphonia 驱动，支持': 'Powered by Rodio + cpal + Symphonia, supporting',
      '；无缝播放（Gapless）与可配置交叉淡入淡出（Crossfade），系统集成媒体键。': '; gapless playback and configurable crossfade, with system media-key integration.',
      '无缝播放（Gapless）与可配置交叉淡入淡出（Crossfade），系统集成媒体键。': 'Gapless playback with configurable crossfade and system media-key integration.',
      'AAC / MP3 / FLAC / WAV / OGG': 'AAC / MP3 / FLAC / WAV / OGG',
      'FFT 频谱实时可视化': 'Real-time FFT spectrum',
      '歌词系统': 'Lyrics System',
      '，翻译合并显示；Apple Music 风格动态歌词；独立桌面歌词窗（透明悬浮）与自定义字体。': ', merged translations, Apple Music-style dynamic lyrics, a standalone transparent desktop lyrics overlay, and custom fonts.',
      '独立桌面歌词窗（透明悬浮）与自定义字体。': 'Standalone desktop lyrics window (transparent overlay) with custom fonts.',
      '翻译合并显示；Apple Music 风格动态歌词': 'Merged translations; Apple Music-style dynamic lyrics.',
      '解析': 'Parses',
      '多格式，翻译合并显示': 'multiple formats with merged translations',
      'LRC / YRC / QRC / TTML / LRC-A2': 'LRC / YRC / QRC / TTML / LRC-A2',
      '均衡器与音效': 'EQ & Effects',
      '10 段参数均衡器，内置 8 种预设（流行、摇滚、爵士、古典等）；低音增强、环绕声模拟（小/中/大空间）、立体声平衡；A/B 双音频输出设备对比。': '10-band parametric EQ with 8 presets (Pop, Rock, Jazz, Classical…); bass boost, surround simulation (small/medium/large), stereo balance; A/B dual output comparison.',
      '插件音源': 'Plugin Sources',
      '插件系统支持': 'The plugin system supports',
      '澜音': 'LanYin',
      '与': 'and',
      '洛雪': 'LuoXue',
      '两类音源插件，以及接入 Subsonic、Navidrome、Jellyfin 等自托管服务器的音乐列表插件；动态安装、配置、测试。': 'source plugins, plus music-list plugins that connect self-hosted servers such as Subsonic, Navidrome, and Jellyfin; install, configure, and test them on the fly.',
      '动态安装 + 配置 + 测试': 'Dynamic install + configure + test',
      '专辑封面主题': 'Album-art Theme',
      '自动提取专辑封面主色，适配明暗模式，生成整套界面配色；动态背景与音频响应式频谱；粒子欢迎页。': 'Auto-extracts dominant colors from album art, adapts to light/dark, and builds a full UI palette; animated background with an audio-reactive spectrum; particle welcome screen.',
      'GPUI 原生渲染': 'GPUI native rendering',
      '下载与数据': 'Downloads & Data',
      '下载管理器：暂停 / 恢复 / 取消 / 重试 / 批量；S3 兼容云存储备份（': 'Download manager: pause / resume / cancel / retry / batch; S3-compatible cloud backup (',
      '加密 + 密码保护）；DLNA 投屏；SQLite 本地库 + 标签编辑。': 'encryption + password); DLNA casting; local SQLite library + tag editing.',
      'S3 备份 · DLNA · 本地扫描': 'S3 backup · DLNA · local scan',
      '从选源到沉浸的聆听流程': 'From Source to Immersion',
      '选好音源，调校音质，进入动态歌词，再用加密备份与投屏把音乐库带到任何地方。': 'Pick a source, tune the sound, dive into dynamic lyrics, then take your library anywhere with encrypted backup and casting.',
      '选择音源': 'Pick a Source',
      '从插件、Subsonic 自托管或本地音乐库中挑选想听的内容。': 'Choose what to play from plugins, Subsonic self-hosting, or your local library.',
      '调校音质': 'Tune the Sound',
      '10 段参数 EQ + 8 预设，加上低音增强与环绕声，调出你的声音。': '10-band parametric EQ + 8 presets, plus bass boost and surround, to shape your sound.',
      '沉浸歌词': 'Immerse in Lyrics',
      'Apple Music 风格动态歌词、翻译合并，或独立桌面悬浮歌词窗。': 'Apple Music-style dynamic lyrics with merged translations, or a standalone desktop overlay.',
      '管理与同步': 'Manage & Sync',
      '下载到本地、S3 加密备份、DLNA 投屏，把音乐库带到任何设备。': 'Download locally, back up to S3, and cast via DLNA to take your library anywhere.',
      '本地优先高保真架构': 'Local-first Hi-Fi Architecture',
      '界面、音频引擎与插件宿主均为 Rust，界面基于 GPUI。核心数据持久化在本地 SQLite，无需云服务即可运行。': 'The UI, audio engine, and plugin host are all Rust, with the UI on GPUI. Core data persists in local SQLite and runs without cloud services.',
      '数据流': 'Data Flow',
      'GPUI 界面 → mio-app 应用状态': 'GPUI UI → mio-app state',
      'mio-core 播放 / 音乐库 / 下载': 'mio-core playback / library / downloads',
      'mio-plugin → QuickJS 沙箱 / 插件': 'mio-plugin → QuickJS sandbox / plugins',
      '原生界面框架': 'Native UI framework',
      '本地持久化 · rusqlite': 'Local persistence · rusqlite',
      'Rust 原生音频引擎': 'Native Rust Audio Engine',
      'Rodio · cpal · Symphonia · rustfft · biquad': 'Rodio · cpal · Symphonia · rustfft · biquad',
      '加密与自动更新': 'Encryption & Auto-update',
      'S3 AES-GCM · Ed25519 签名 · 无云依赖即可运行': 'S3 AES-GCM · Ed25519 signatures · runs without cloud dependency',
      '一个应用，全部能力': 'One App, Every Capability',
      '能力项': 'Capability',
      '技术': 'Tech',
      '状态': 'Status',
      '音频格式支持': 'Audio format support',
      '均衡器预设': 'EQ presets',
      '10 段参数 · 8 内置预设': '10-band parametric · 8 built-in presets',
      '歌词格式': 'Lyrics formats',
      '插件音源': 'Plugin sources',
      '澜音 · 洛雪 + 音乐列表插件': 'LanYin · LuoXue + music-list plugins',
      '专辑色主题': 'Album-art theme',
      '封面主色 · 明暗适配': 'Cover colors · light/dark',
      '下载管理': 'Download manager',
      '暂停 · 恢复 · 批量 · 重试': 'Pause · resume · batch · retry',
      'S3 加密备份': 'S3 encrypted backup',
      'AES-GCM · 密码保护': 'AES-GCM · password protected',
      'AES-GCM + 密码保护': 'AES-GCM + password protection',
      'DLNA 投屏': 'DLNA casting',
      '设备发现 · 播放控制': 'Device discovery · playback control',
      '自动更新': 'Auto-update',
      'GitHub Releases · Ed25519': 'GitHub Releases · Ed25519',
      '国际化': 'Internationalization',
      '中文 · English': 'Chinese · English',
      '本地优先，音乐库在你手里': 'Local-first. Your Library Stays With You.',
      'Mio Music 是本地优先的桌面应用，不依赖中心服务。音乐库、播放列表与设置主要保存在本地 SQLite，S3 备份采用 AES-GCM 加密 + 密码保护，密钥由你自管。': 'Mio Music is a local-first desktop app with no central service dependency. Your library, playlists, and settings stay in local SQLite, and S3 backups use AES-GCM encryption with a password you control.',
      '本项目不直接获取 / 存储 / 传输任何音乐数据，仅提供插件运行框架。通过插件获取的数据，其合法性由插件提供者与用户自行负责。': 'This project does not fetch, store, or transmit any music data — it only provides a plugin runtime. The legality of data obtained through plugins is the responsibility of plugin providers and users.',
      '无云依赖': 'No cloud dependency',
      '加密备份': 'Encrypted backup',
      '签名自动更新': 'Signed auto-update',
      '开源免费': 'Free and open source',
      '本地优先': 'Local-first',
      'SQLite · 无云依赖': 'SQLite · no cloud dependency',
      '签名更新': 'Signed updates',
      'Ed25519 签名验证': 'Ed25519 signature verification',
      '插件框架': 'Plugin framework',
      '不托管音乐数据': 'Hosts no music data',
      'GitHub Releases · 免费开源': 'GitHub Releases · Free and open source',
      '下载适合你的桌面版': 'Download the Desktop Build for Your System',
      '自动识别当前设备，并从 GitHub Releases 读取最新版本与安装包地址。': 'Automatically detects your device and reads the latest version and installer links from GitHub Releases.',
      '当前识别': 'Detected system',
      '正在识别系统...': 'Detecting system...',
      '最新版本': 'Latest version',
      '正在读取...': 'Loading...',
      '正在读取最新安装包列表...': 'Loading the latest installer list...',
      '打开下载页': 'Open download page',
      '未能自动识别，请手动选择': 'Could not detect your system. Choose manually.',
      '没有找到当前系统的直接安装包，已保留 GitHub Release 下载页。': 'No direct installer was found for this system. Keeping the GitHub Releases page.',
      '无法读取最新安装包列表，已保留 GitHub Release 下载页。': 'Could not load the latest installer list. Keeping the GitHub Releases page.',
      '推荐': 'Recommended',
      '在 GitHub 上 Star →': 'Star on GitHub →',
      '当前处于开发阶段：macOS 已有开发包，Windows 与 Linux 仍在验收中。也可以按文档从源码构建。': 'Still in development: macOS has development builds, while Windows and Linux are being validated. You can also build from source by following the docs.',
      '从源码构建': 'Build from source',
      '基于 Rust + GPUI 的跨平台桌面音乐播放器。Rust 原生引擎、均衡器、动态歌词与插件多音源，数据优先留在本机。': 'A cross-platform desktop music player built with Rust and GPUI. Native Rust engine, EQ, dynamic lyrics, and plugin sources keep data local by default.',
      '产品': 'Product',
      '资源': 'Resources',
      '提交 Issue': 'Submit Issue',
      '源码': 'Source',
      '用 JavaScript 扩展音乐来源': 'Extend Music Sources with JavaScript',
      '列表插件接入自托管服务器，音源插件解析播放地址。单文件脚本，无需编译，运行在受限的 QuickJS 沙箱里。': 'List plugins connect self-hosted servers and source plugins resolve playback URLs. Single-file scripts, no compilation, running in a restricted QuickJS sandbox.',
      '音乐列表插件': 'Music-list Plugins',
      '搜索、歌单、专辑、发现、歌手、歌词，并可自行提供播放与下载地址。内置 Subsonic、Navidrome、Jellyfin、Emby、Plex、Songloft。': 'Search, playlists, albums, discovery, singers, and lyrics, with optional playback and download URLs. Subsonic, Navidrome, Jellyfin, Emby, Plex, and Songloft are included.',
      '音源插件': 'Source Plugins',
      '按来源与音质解析播放地址，兼容澜音脚本，并自动转换洛雪脚本。': 'Resolve playback URLs by source and quality. LanYin scripts are supported and LuoXue scripts are converted automatically.',
      '受限沙箱': 'Restricted Sandbox',
      '没有文件系统、进程与 require；单次调用 30 秒，请求次数、响应体与内存均有上限。': 'No filesystem, processes, or require. Each call is limited to 30 seconds, with caps on requests, response size, and memory.',
      '阅读插件开发文档 →': 'Read the Plugin Docs →',
      '查看内置插件源码': 'View Built-in Plugin Source',
      'GitHub 仓库': 'GitHub Repository',
      'README 文档': 'README',
      '© 2026 Mio Music · 开源免费 · 由 Mio 维护': '© 2026 Mio Music · Free and open source · Maintained by Mio'
    },
    attrs: {
      'Mio Music 播放主界面截图': 'Mio Music main player screenshot',
      'Mio Music iPhone Duo 展开与折叠双屏演示图': 'Mio Music on iPhone Duo in unfolded and folded views',
      'Mio Music 10 段均衡器与音效截图': 'Mio Music 10-band EQ & effects screenshot',
      'Mio Music 频谱可视化截图': 'Mio Music spectrum visualizer screenshot',
      'Mio Music 下载管理截图': 'Mio Music download manager screenshot',
      'Mio Music 插件管理截图': 'Mio Music plugin manager screenshot',
      '上一张截图': 'Previous screenshot',
      '下一张截图': 'Next screenshot',
      '查看播放主界面': 'View main player screenshot',
      '查看 iPhone Duo 双屏演示': 'View iPhone Duo in unfolded and folded views',
      '查看 10 段均衡器与音效': 'View 10-band EQ & effects screenshot',
      '查看频谱可视化': 'View spectrum visualizer screenshot',
      '查看下载管理': 'View download manager screenshot',
      '查看插件管理': 'View plugin manager screenshot',
      '产品截图轮播': 'Product screenshot carousel',
      '软件下载': 'Software downloads',
      '下载': 'Download',
      '推荐下载 macOS 版本': 'Recommended macOS download',
      '推荐下载 Windows 版本': 'Recommended Windows download',
      '推荐下载 Linux 版本': 'Recommended Linux download',
      '下载 macOS 版本': 'Download macOS version',
      '下载 Windows 版本': 'Download Windows version',
      '下载 Linux 版本': 'Download Linux version'
    }
  }
};
var currentLang = 'zh';
var translations = i18n.en.text;
var attrTranslations = i18n.en.attrs;
var originalText = new Map();
var originalAttrs = new Map();
var activeCarouselIndex = 0;
var currentOS = 'unknown';
var latestAssetName = '';
var downloadRequestId = 0;
