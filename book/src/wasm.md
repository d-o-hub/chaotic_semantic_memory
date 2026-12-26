# WASM Bindings

## Building

```bash
rustup target add wasm32-unknown-unknown
cargo build --target wasm32-unknown-unknown --no-default-features --features wasm
```

Using the repository's canonical build script (the same one CI validates and
the release workflow publishes):

```bash
scripts/build-wasm.sh release-web wasm/pkg   # optimised package for npm
scripts/build-wasm.sh dev-nodejs  wasm/pkg-node  # fast Node smoke build
```

It prints the package directory, the artifact size and its SHA-256.

## JavaScript API

```javascript
import init, { WasmFramework, random_hypervector } from 'chaotic_semantic_memory';

await init();

// Create framework
const framework = await WasmFramework.new();

// Inject concept
const vector = random_hypervector();
await framework.inject_concept('my-concept', vector);

// Query similar
const hits = await framework.probe(vector, 10);
console.log(hits); // [{id: 'my-concept', score: 1.0}]

// Create association
await framework.associate('cat', 'dog', 0.8);

// Process sequence
const sequence = [
    new Float32Array([0.1, 0.2, ...]),
    new Float32Array([0.3, 0.4, ...])
];
const resultVector = await framework.processSequence(sequence);

// Export/Import
const exported = await framework.exportToBytes();
await framework.importFromBytes(exported, false); // false = replace, true = merge
```

Exported bytes use the shared bounded `CSMBIN01` envelope: format version `1`,
codec identifier `2` (Postcard), then the encoded payload. Imports also read the
legacy version-1 fixed-bincode envelope and the two historical un-enveloped
bincode encodings. Replacement validates the entire payload before changing
memory; invalid associations reject the whole import rather than being skipped.

## TypeScript Types

```typescript
interface Concept {
    id: string;
    vector: Uint8Array;
    metadata?: string;
}

interface SimilarityHit {
    id: string;
    score: number;
}

declare class WasmFramework {
    inject_concept(id: string, vector: Uint8Array): Promise<void>;
    get_concept(id: string): Promise<Concept | null>;
    delete_concept(id: string): Promise<void>;
    probe(vector: Uint8Array, topK: number): Promise<SimilarityHit[]>;
    associate(from: string, to: string, strength: number): Promise<void>;
    get_associations(id: string): Promise<SimilarityHit[]>;
    disassociate(from: string, to: string): Promise<void>;
    update_concept(id: string, vector: Uint8Array): Promise<void>;
    processSequence(inputs: Float32Array[]): Promise<Uint8Array>;
    exportToBytes(): Promise<Uint8Array>;
    importFromBytes(data: Uint8Array, merge: boolean): Promise<number>;
    neighbors(id: string, minStrength: number): Promise<string[]>;
    bfs(start: string): Promise<string[]>;
    shortest_path(from: string, to: string): Promise<string[] | null>;
}

declare function random_hypervector(): Uint8Array;

declare class WasmFramework {
    static bundle(vectors: Uint8Array[]): Uint8Array;
    static bind(a: Uint8Array, b: Uint8Array): Uint8Array;
    static cosine_similarity(a: Uint8Array, b: Uint8Array): number;
}
```

## Limitations

- **No persistence** - `libSQL` persistence is bypassed/unavailable on `wasm32-unknown-unknown` and threading guards
  (`#[cfg(not(target_arch = "wasm32"))]`) dictate compilation.
- **No threading** - Rayon parallelization is gated
- **Memory only** - All data is in-memory for browser context

## NPM Package

```bash
npm install @d-o-hub/chaotic_semantic_memory
```

Or use directly with npx:

```bash
npx @d-o-hub/chaotic_semantic_memory
```
