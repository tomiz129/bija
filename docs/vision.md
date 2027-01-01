# Original project vision

**English** · [日本語](開発構想書.md)

This historical outline explains the intended scope. See the [roadmap](roadmap.md) for implementation order.

Start with one language that can express both short scripts and system components. Keep the meaning of common code consistent. Let the environment restrict available operations. Use typed interfaces between components so a command can be reused from an interactive shell or a graphical application.

## Layers

Build the compiler and testable language core first. Add a freestanding runtime, a minimal kernel, drivers and services behind restricted interfaces. Keep application code away from hardware access. Share service operations between the shell and graphical tools. Validate permissions at service boundaries even when a caller uses a safe wrapper.

## Design artifacts

The original diagrams and directory sketches below illustrate the proposal. They do not describe the installed toolchain.

```mermaid
flowchart TD
    A[標準アプリ・ユーザーアプリ・CLI・シェル]
    F[アプリケーションフレームワーク]
    S[システムサービス・データ・描画ライブラリ]
    I[型付きIPC・Capability]
    K[最小カーネル]
    H[ハードウェア]
    A --> F --> S --> I --> K --> H
    A --> I
    L[共通言語仕様・コンパイラ・開発ツール] -.-> A
    L -.-> F
    L -.-> S
    L -.-> K
```

```mermaid
flowchart TD
    H[人間: GUI] --> C[型付き共通コマンド]
    T[シェル・CLI] --> C
    AI[AIエージェント] --> C
    C --> V[権限・入力検証]
    V --> E[実行・構造化結果]
    E --> A[監査・可能な範囲のUndo]
```

```text
/
├── AGENTS.md
├── README.md
├── LICENSE
├── docs/
│   ├── vision.md
│   ├── principles.md
│   ├── architecture.md
│   ├── language/
│   │   ├── core.md
│   │   ├── system.md
│   │   ├── application.md
│   │   ├── syntax.md
│   │   ├── type-system.md
│   │   └── memory-model.md
│   ├── decisions/
│   ├── guides/
│   └── roadmap.md
├── language/
│   ├── compiler/
│   ├── runtime/
│   ├── std/
│   └── tools/
├── kernel/
├── drivers/
├── services/
├── libraries/
├── framework/
├── apps/
├── tools/
└── tests/
```
