[doc('Serve the docsite with live reload (installs dependencies first)')]
[group('docsite')]
docsite-dev:
    cd docsite && pnpm install --frozen-lockfile && pnpm dev

[doc('Build the docsite into docsite/doc_build')]
[group('docsite')]
docsite-build:
    cd docsite && pnpm install --frozen-lockfile && pnpm build
