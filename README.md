# wgpu-3dwalker

wgpuを使った3Dウォーカーゲーム開発プロジェクト。
GPU計算とレンダリングを統一したアーキテクチャを学習する。

## 目的

1. **wgpu学習**: モダンなGPU API (Vulkan/DX12/Metal) のRustバインディング
2. **GPU統一アーキテクチャ**: 計算と描画で同じメモリ空間を使う設計
3. **CUDA vs wgpu比較**: メモリ空間の違いとその影響の考察

## なぜwgpuか（CUDAとの違い）

### メモリ空間の問題

```
【CUDA + 別の描画API（OpenGL/wgpu）】

CUDA Memory          wgpu/OpenGL Memory
┌──────────┐         ┌──────────┐
│ 物理演算  │ ──────→ │ 描画     │
│ 結果     │  CPU経由  │ データ   │
└──────────┘  コピー   └──────────┘
             ↑
        ボトルネック！

【wgpu統一】

wgpu Buffer (GPU Memory)
┌─────────────────────────────────┐
│ 同じバッファを計算と描画で共有    │
└─────────────────────────────────┘
     ↑                    ↑
 Compute Shader      Render Pipeline
 (物理演算)          (描画)
     ↓                    ↓
  転送不要！GPU内で完結
```

### 比較表

| 項目 | CUDA + wgpu | wgpu統一 |
|------|-------------|----------|
| 計算シェーダー | PTX | WGSL |
| メモリ空間 | 別々 | 共有 |
| データ転送 | GPU→CPU→GPU | 不要 |
| 複雑さ | 高 | 低〜中 |
| 性能 | △ | ◎ |

## ゲーム仕様

### 操作
- **WASD**: キャラクター移動
- **マウス**: 視点変更
- **スペース**: ジャンプ

### ゲーム内容
- 転がるボールを避けながらリンゴを取る
- ボールにぶつかると体力減少
- 体力がなくなるとゲームオーバー
- リンゴを取るとゲームクリア

### キャラクター骨格
12パーツの関節構造:
- 頭、首、肩、腕、両手
- 背中、胸、腰、膝、両足、足首

## アーキテクチャ

```
┌─────────────────────────────────────────────────────┐
│ Game Loop                                           │
├─────────────────────────────────────────────────────┤
│                                                     │
│  [Input] ─→ [Update] ─→ [Compute] ─→ [Render]      │
│              (CPU)       (GPU)        (GPU)         │
│                            │            │           │
│                            └────────────┘           │
│                            同じGPUバッファを共有      │
│                                                     │
└─────────────────────────────────────────────────────┘
```

### Compute Shader (WGSL)
- 骨格アニメーション（行列計算）
- 物理演算（位置・速度更新）
- 衝突検出（キャラ vs ボール）

### Render Pipeline
- 頂点シェーダー
- フラグメントシェーダー

## ディレクトリ構造

```
wgpu-3dwalker/
├── src/
│   ├── main.rs           # エントリーポイント
│   ├── app.rs            # アプリケーション状態
│   ├── renderer.rs       # wgpuレンダラー
│   ├── compute.rs        # Compute Shader管理
│   ├── input.rs          # 入力処理
│   ├── game/
│   │   ├── mod.rs
│   │   ├── character.rs  # キャラクター（骨格）
│   │   ├── physics.rs    # 物理演算
│   │   └── collision.rs  # 衝突検出
│   └── shaders/
│       ├── render.wgsl   # 描画シェーダー
│       └── compute.wgsl  # 計算シェーダー
├── docs/
│   └── study/
│       ├── wgpu_vs_cuda.md        # メモリ空間の比較考察
│       └── compute_shader.md      # Compute Shader学習
└── README.md
```

## 参考リソース

- [wgpu公式](https://wgpu.rs/)
- [Learn Wgpu](https://sotrh.github.io/learn-wgpu/)
- [WGSL仕様](https://www.w3.org/TR/WGSL/)
