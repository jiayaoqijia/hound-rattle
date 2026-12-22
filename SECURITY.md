# Security

This is an unaudited research preview. Use synthetic or otherwise controlled data.
Report suspected vulnerabilities through [private reporting](https://github.com/jiayaoqijia/hound-rattle/security/advisories/new).
Include the revision, minimal generated input, budgets, reader or writer behavior and
observed effect. Keep recordings, private paths and credentials out of reports.

Set explicit header and payload byte limits on reads and a payload limit on writes.
Bound I/O time and any storage or allocations in your application separately.
A header can claim more samples than the transport can deliver. Consume every
result and check finalization. Discard failed output even if its prefix looks valid.
The parser leaves trailing bytes unchecked. A successful seek need not prove the
underlying data exists. Float samples may contain NaNs, infinities or extreme values.
Do not send samples directly to audio hardware. The API does no gain control,
speaker mapping, normalization or validation of sound levels.
