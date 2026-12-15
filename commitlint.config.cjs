module.exports = {
  extends: ['@commitlint/config-conventional'],
  rules: {
    'body-max-line-length': [0],
    'scope-enum': [
      2,
      'always',
      [
        'singularity',
        'reservoir',
        'framework',
        'persistence',
        'cli',
        'cli-npm',
        'wasm',
        'retrieval',
        'embedding',
        'mcp',
        'observability',
        'bridge',
        'duckdb',
        'chaos',
        'goap',
        'memory',
        'core',
        'encoder',
        'traits',
        'deps',
        'ci',
        'hyperdim_binary',
        'codacy',
        'docs',
        'release',
        'clippy',
        'lints',
        // The tooling-gate scopes sit beside each other: `clippy`, `lints`,
        // `loc-gate` and now `commitlint` itself, so a change to the lint
        // configuration can name the gate it changes.
        'commitlint',
        'build',
        'loc-gate',
        'workspace',
        'agents',
        'harness',
        // Worktree/checkout hygiene tooling (`scripts/worktree-hygiene.sh` and
        // the AGENTS rule 12 workflow it drives). Named by #1141's title; the
        // `harness` scope covers the do-harness CLI contract, this one the
        // operator wrapper.
        'hygiene'
      ]
    ],
  },
  ignores: [
    (message) => message.includes('Co-authored-by: codacy-production[bot]'),
    (message) => /^Update .*/.test(message) && message.includes('bot'),
    (message) => message.includes('---\nupdated-dependencies:'),
    (message) => /^(ci|chore)\(deps\)\(deps\):/.test(message),
    (message) => /^Merge branch .+ into/.test(message),
    (message) => /^Merge remote-tracking branch/.test(message),
    (message) => /^Merge pull request/.test(message),
    (message) => /^Revert /.test(message),
    (message) => /^Potential fix/.test(message),
    // Jules bot automated commits that may not follow conventional commit format
    (message) => /^\w/.test(message) && !message.includes(':') && message.includes('(#'),
  ],
};
