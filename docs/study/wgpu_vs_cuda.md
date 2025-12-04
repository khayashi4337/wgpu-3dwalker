# wgpu vs CUDA: メモリ空間の違いと設計への影響

## 概要

GPU計算と描画を組み合わせる際、使用するAPIによってメモリ管理が大きく異なる。
本稿では、CUDAとwgpuのメモリ空間の違いを考察し、
なぜwgpu統一アーキテクチャが効率的かを解説する。

## メモリ空間とは

GPUプログラミングにおける「メモリ空間」とは、
GPUが直接アクセスできるメモリ領域のこと。

```
┌─────────────────────────────────────────────────────────┐
│ システム構成                                              │
├─────────────────────────────────────────────────────────┤
│                                                         │
│  CPU ←──────→ RAM (ホストメモリ)                         │
│                  ↑                                      │
│                  │ PCIe                                 │
│                  ↓                                      │
│  GPU ←──────→ VRAM (デバイスメモリ)                      │
│                                                         │
└─────────────────────────────────────────────────────────┘
```

## CUDA + wgpu/OpenGLの問題

### 別々のメモリ空間

CUDAとwgpu/OpenGLは**独立したメモリ管理システム**を持つ。

```
CUDA:
┌────────────────────┐
│ CUdeviceptr        │ ← CUDA Driver API が管理
│ cudaMalloc()       │
│ cudaMemcpy()       │
└────────────────────┘

wgpu:
┌────────────────────┐
│ wgpu::Buffer       │ ← wgpu (Vulkan/DX12/Metal) が管理
│ device.create_buffer() │
│ queue.write_buffer()   │
└────────────────────┘
```

これらは**同じGPU上にあっても直接共有できない**。

### なぜ共有できないか

1. **メモリアロケータが別**: CUDA と Vulkan/DX12 は独自のメモリ管理
2. **アドレス空間が別**: CUdeviceptr と VkBuffer は互換性なし
3. **同期機構が別**: CUDA Stream と Vulkan Queue は連携困難

### データ転送が必要

```
CUDA計算結果を描画に使う場合:

[CUDA Memory]
     │
     │ cudaMemcpy (Device → Host)
     ↓
[CPU Memory (RAM)]
     │
     │ queue.write_buffer()
     ↓
[wgpu Buffer]

→ GPU → CPU → GPU の往復が発生！
```

### 性能への影響

```
PCIe 3.0 x16 の帯域幅: 約12 GB/s

1フレームあたり10MBのデータを転送する場合:
10MB ÷ 12GB/s = 0.83ms (片道)
往復: 1.66ms

60fps目標: 16.67ms/frame
→ 転送だけで約10%の時間を消費
```

## wgpu統一アーキテクチャ

### 同一メモリ空間

wgpuでは、Compute ShaderとRender Pipelineが**同じバッファを共有**できる。

```rust
// バッファ作成（一度だけ）
let physics_buffer = device.create_buffer(&wgpu::BufferDescriptor {
    label: Some("Physics Buffer"),
    size: buffer_size,
    usage: wgpu::BufferUsages::STORAGE   // Compute Shaderで使用
         | wgpu::BufferUsages::VERTEX,   // 描画でも使用
    mapped_at_creation: false,
});

// Compute Shader で物理演算
compute_pass.set_bind_group(0, &physics_bind_group, &[]);
compute_pass.dispatch_workgroups(n / 256, 1, 1);

// 同じバッファを描画に使用（転送不要！）
render_pass.set_vertex_buffer(0, physics_buffer.slice(..));
render_pass.draw(0..vertex_count, 0..1);
```

### パイプライン間のデータ共有

```
┌─────────────────────────────────────────────────────────┐
│ wgpu統一パイプライン                                      │
├─────────────────────────────────────────────────────────┤
│                                                         │
│  physics_buffer (GPU Memory)                            │
│  ┌─────────────────────────────────────────────┐       │
│  │ positions: [vec3; N]                        │       │
│  │ velocities: [vec3; N]                       │       │
│  │ ...                                         │       │
│  └─────────────────────────────────────────────┘       │
│           ↑                      ↑                     │
│           │                      │                     │
│  ┌────────┴────────┐    ┌───────┴────────┐            │
│  │ Compute Shader  │    │ Vertex Shader  │            │
│  │ (物理演算)       │    │ (描画)          │            │
│  │ @binding(0)     │    │ @location(0)   │            │
│  └─────────────────┘    └────────────────┘            │
│                                                         │
│  → 同じバッファを参照、転送不要                            │
│                                                         │
└─────────────────────────────────────────────────────────┘
```

## 具体例: 物理演算 + 描画

### CUDA + wgpu (非効率)

```rust
// 1. CUDA で物理演算
let cuda_positions = cuda_malloc(n * sizeof(Vec3))?;
physics_kernel<<<grid, block>>>(cuda_positions, dt);

// 2. CPU にコピー (遅い！)
let mut host_positions = vec![Vec3::ZERO; n];
cuda_memcpy_d2h(&mut host_positions, cuda_positions)?;

// 3. wgpu にコピー (遅い！)
queue.write_buffer(&wgpu_buffer, 0, bytemuck::cast_slice(&host_positions));

// 4. 描画
render_pass.set_vertex_buffer(0, wgpu_buffer.slice(..));
```

### wgpu 統一 (効率的)

```rust
// 1. wgpu で物理演算
{
    let mut compute_pass = encoder.begin_compute_pass(&Default::default());
    compute_pass.set_pipeline(&physics_pipeline);
    compute_pass.set_bind_group(0, &physics_bind_group, &[]);
    compute_pass.dispatch_workgroups(n / 256, 1, 1);
}

// 2. 同じバッファで描画 (転送不要！)
{
    let mut render_pass = encoder.begin_render_pass(&render_pass_desc);
    render_pass.set_pipeline(&render_pipeline);
    render_pass.set_vertex_buffer(0, positions_buffer.slice(..));
    render_pass.draw(0..n as u32, 0..1);
}
```

## CUDA-OpenGL Interop（代替案）

CUDAとOpenGLの間でメモリを共有する方法も存在する。

```cpp
// OpenGLバッファをCUDAに登録
GLuint gl_buffer;
glGenBuffers(1, &gl_buffer);
glBindBuffer(GL_ARRAY_BUFFER, gl_buffer);
glBufferData(GL_ARRAY_BUFFER, size, nullptr, GL_DYNAMIC_DRAW);

cudaGraphicsResource* cuda_resource;
cudaGraphicsGLRegisterBuffer(&cuda_resource, gl_buffer, cudaGraphicsMapFlagsWriteDiscard);

// 使用時にマップ
cudaGraphicsMapResources(1, &cuda_resource);
void* cuda_ptr;
cudaGraphicsResourceGetMappedPointer(&cuda_ptr, &size, cuda_resource);

// CUDAカーネル実行
physics_kernel<<<grid, block>>>((Vec3*)cuda_ptr, dt);

// アンマップしてOpenGLで使用
cudaGraphicsUnmapResources(1, &cuda_resource);
glDrawArrays(GL_POINTS, 0, n);
```

### Interopの問題点

1. **wgpuでは使えない**: wgpuはVulkan/DX12/Metalのラッパーで、CUDA Interop未対応
2. **複雑**: 登録、マップ、アンマップの管理が必要
3. **NVIDIAのみ**: AMD/Intelでは使えない
4. **オーバーヘッド**: マップ/アンマップに時間がかかる

## 結論

| 観点 | CUDA + wgpu | CUDA + OpenGL Interop | wgpu統一 |
|------|-------------|----------------------|----------|
| 転送コスト | 高 | 低〜中 | なし |
| 実装複雑さ | 中 | 高 | 低 |
| ベンダー互換 | △ | × (NVIDIA only) | ◎ |
| 学習コスト | 中 | 高 | 中 |
| **推奨度** | △ | △ | ◎ |

### 使い分け

- **wgpu統一**: 新規プロジェクト、クロスプラットフォーム、ゲーム
- **CUDA + Interop**: 既存CUDAコードの活用、NVIDIA限定環境
- **CUDA + 別API**: 学習目的、プロトタイプ（性能は妥協）

## 参考

- [wgpu Compute Shader](https://wgpu.rs/)
- [CUDA-OpenGL Interop](https://docs.nvidia.com/cuda/cuda-c-programming-guide/index.html#opengl-interoperability)
- [Vulkan-CUDA Interop](https://docs.nvidia.com/cuda/cuda-c-programming-guide/index.html#vulkan-interoperability)
