# RAINY PDF — Acrobat-class product roadmap

Status: active engineering roadmap  
Baseline: `main` at `d24664c4f332404cd32a0634c03b0cfa001a83b4`  
Working branch: `feat/acrobat-parity`

## Product objective

Evolve RAINY PDF from the current offline-first Mongolian Windows PDF editor into a professional document platform that can cover the core daily workflows of Adobe Acrobat Pro. This is a capability target, not a claim of feature parity or certification.

Product principles:
- Mongolian-first UX, with English UI as a supported second language.
- Offline-first: document content remains on the user's device unless the user explicitly chooses a connected service.
- Non-destructive editing and safe Save As by default.
- Large-document responsiveness, recoverable operations, accessibility and keyboard-first workflows.
- Explicitly distinguish image signatures from certificate-backed digital signatures.
- Never describe a PDF as securely redacted, signed, accessible or PDF/A-compliant without validating the exported artifact.

## Baseline verified from repository

The current `main` branch already contains a Windows desktop application based on PySide6 and PyMuPDF, with:
- PDF viewing, text search/copy, page thumbnails and zoom.
- Text insertion and limited replacement, image/signature-image insertion, annotations, overlay movement/deletion and undo/redo.
- Page rotation, deletion, duplication, reorder, merge and split.
- True redaction workflow, image/PDF conversion and lossless optimization.
- Mongolian/English OCR, searchable PDF and OCR text review.
- PDF-to-DOCX, PDF table-to-XLSX, Office-to-PDF using bundled LibreOffice.
- Print workflows, ID/photo sheet layouts, background jobs and Windows installer pipeline.

The checked-in validation note reports 29 passing Windows build tests for build 3, but the latest repository commits and Actions run visible at the time of this roadmap are from 2026-10-15. Re-run the full pipeline before relying on that result for a new release.

## Feature gaps against an Acrobat-class product

The existing design explicitly defers AcroForms, document comparison, batch processing and certificate-backed digital signatures. The README also documents limits in paragraph reflow, complex layout conversion, scanned-document editing, and signed-PDF editing. These are not complete today.

## Delivery phases

### P0 — Release engineering and quality baseline

- Re-run Linux-supported tests and Windows packaged CI from this branch.
- Establish deterministic PDF fixtures: text, images, vector graphics, annotations, forms, encryption, signatures, malformed files, rotated/cropped pages, large files and Mongolian Unicode.
- Add performance baselines for open, first-page render, page navigation, search, save and OCR.
- Add crash-safe autosave/recovery journal with explicit privacy controls.
- Add structured diagnostics that never record document contents, passwords or personal file paths.
- Add software bill of materials, dependency/license audit, signed release artifacts and reproducible runtime manifest.

Acceptance:
- All existing tests pass on supported platforms.
- Windows clean-user install, upgrade, rollback and uninstall are tested.
- No regression in source-file immutability, redaction, cancellation cleanup or atomic export.
- Performance thresholds are measured on named reference hardware rather than asserted without evidence.

### P1 — Interactive forms (AcroForms)

- Detect and render existing PDF form widgets.
- Fill text, checkbox, radio, dropdown and list fields.
- Add, edit, rename, duplicate and delete supported form fields.
- Configure required/read-only/multiline/format/tooltip properties where supported by the engine.
- Reset forms, validate required fields and export flattened copies.
- Preserve field names, values, appearance streams and widget geometry across save/reopen.
- Add keyboard tab order and accessible labels where supported.

Acceptance:
- Round-trip fixtures for every supported widget type.
- Form values remain correct after save, reopen, merge and split where applicable.
- Malformed or unsupported widgets fail safely without silently dropping values.
- Flattened output no longer exposes interactive widgets but preserves visible values.

### P2 — Certificate-backed digital signatures and trust

- Separate visual signature images from cryptographic signatures in the UI and data model.
- Sign PDFs using user-provided PKCS#12/PFX certificates, with private-key handling isolated from logs and crash reports.
- Support timestamping only through an explicitly configured trusted TSA.
- Validate signer certificate chains, signature byte ranges, document modification state, revocation status where online trust services are configured, and timestamp status.
- Show clear trust states: valid, invalid, unknown/untrusted, expired, revoked, or modified after signing.
- Preserve incremental-save semantics required by signed PDFs.
- Do not claim a signature is legally qualified or legally valid in a jurisdiction without the required trust framework and compliance review.

Acceptance:
- Test with generated test certificates and independently validated fixtures.
- Verify signed output using an independent PDF signature validator.
- Detect post-signature modifications and broken byte ranges.
- Private keys are never persisted unless the user explicitly chooses an encrypted credential store.

### P3 — Document comparison and review

- Compare two PDFs page-by-page.
- Detect added/removed/changed text, images and visual regions.
- Provide synchronized side-by-side navigation and overlay/difference views.
- Export a comparison report with page references and change categories.
- Add reviewer comments, stamps and annotation summaries.

Acceptance:
- Stable results on fixtures with known additions, deletions, moves and page reorder.
- Visual difference thresholds documented; raster anti-aliasing alone must not be reported as substantive text changes.
- Comparison never modifies source documents.

### P4 — Batch and automation

- Batch OCR, optimize, convert, watermark, rotate, split, merge, rename and export.
- Queue management, pause/resume/cancel, retries and per-file results.
- Presets and watched folders with opt-in configuration.
- CLI for scripted local workflows; stable exit codes and JSON result mode.
- Safe handling of duplicate filenames, partial failure, disk-full and cancellation.

Acceptance:
- Batch job isolation and bounded memory usage.
- A failure in one input does not corrupt other outputs.
- Idempotent retry behavior and a complete per-file audit log without document content.

### P5 — Professional editing and document production

- Improve native text editing: font mapping, text blocks, paragraph boundaries, line spacing and layout-aware replacement.
- Object selection for text, images, vector paths and annotations.
- Image crop/replace, layers and object ordering where the PDF format permits.
- Page labels, bookmarks/outlines, headers/footers, Bates numbering, watermarks and page backgrounds.
- Page extraction/insertion with named ranges and drag-reorder.
- Advanced compression with explicit image-quality presets and before/after size reporting.
- PDF/A validation/conversion and accessibility tagging as separate, validated workflows.

Acceptance:
- Unsupported edit cases are detected before mutation and explained.
- Exported PDFs are reopened and structurally validated.
- PDF/A and accessibility claims require independent validators and conformance reports.

### P6 — Enterprise readiness

- Optional organization policy, deployment configuration and managed update channels.
- Admin controls for defaults, retention, offline-only policy and permitted integrations.
- Enterprise logging with metadata-only event options.
- SSO only if a cloud/organization service is introduced; local desktop mode must continue without sign-in.
- Commercial support, update signing, vulnerability response and dependency patch policy.

Acceptance:
- Threat model and security review.
- Signed installers and verified update chain.
- Documented support lifecycle and vulnerability disclosure process.

## Architecture constraints

- Keep document domain commands independent from Qt widgets and PyMuPDF objects.
- Keep engine operations behind adapters so a commercial PDF SDK can be evaluated without rewriting the UI.
- Run untrusted PDF/Office parsing and expensive operations in owned worker processes with resource/time limits.
- Use atomic output replacement and validate every exported artifact by reopening it.
- Preserve original bytes until the user explicitly saves a new copy.
- Maintain deterministic IDs for pages, fields, annotations and review changes across session operations.
- Every new behavior must have a failing test before implementation and a passing focused/full suite after implementation.

## Licensing and commercial decision gate

The current application uses PyMuPDF under AGPLv3 and is distributed under AGPLv3. Before offering a closed-source commercial desktop build, obtain appropriate licensing advice and evaluate a commercial PDF SDK or a compliant open-source distribution model. Qt, Tesseract, LibreOffice, fonts and all bundled runtimes require continuing license-notice and redistribution review. This roadmap does not grant rights to third-party components.

## Release gates

A feature is not complete because its button exists. It is complete only when:
1. The user flow works end-to-end.
2. The output is reopened and independently validated where applicable.
3. Tests cover normal, malformed, boundary, cancellation and failure cases.
4. UI states, keyboard navigation and Mongolian localization are complete.
5. Offline installer and clean Windows installation are tested.
6. README, user guide, limitations and release notes describe only verified behavior.

## Implementation status (feature branch)

Prototype code and desktop entry points have been added for:
- Basic AcroForm text, checkbox and dropdown creation/filling with a desktop workflow.
- PKCS#12 certificate-backed signing and signature integrity/validity inspection using pyHanko. Trust is not asserted without a configured trust framework.
- Text and raster-based page comparison.
- Background batch lossless compression.

The first focused Windows test run passed 26 tests; a later branch update added checkbox/dropdown coverage and a full package/install workflow that must be re-run against the latest commit. They are not a declaration of Acrobat parity. Remaining work includes complete form widget types and form design UX, trusted certificate chain/OCSP/CRL/TSA integration, richer compare reports, broader batch actions, advanced object editing, PDF/A conversion/independent validation, PDF tagging/accessibility, threat-model review, performance profiling, and signed production installer/release verification.

## Immediate next implementation slice

Continue P1 AcroForms:
1. Add fixture-driven tests for text, checkbox, radio and choice widgets.
2. Add a domain command model for field creation and updates.
3. Implement the PyMuPDF adapter with round-trip validation.
4. Add form field list and properties panel to the editor.
5. Add keyboard navigation, reset, required-field validation and flatten export.
6. Run focused tests, full suite, Windows packaged CI and independent PDF viewer verification.
