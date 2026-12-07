# Architecture and code health

Trace the present requirement through ingress, state owner, lifecycle/effect adapters, public interface and tests. Name each added concept and its real consumer. Check authority, async ordering, partial failure, cancellation and recovery where they exist.

Assess four dimensions with concrete source evidence and counterevidence:

- Cognitive overhead: concepts, states and ordering rules a maintainer must hold together. Does the interface hide complexity or move it into callers?
- Locality: can a reader find the owner, callers, tests and rationale from task language? Record actual wrong turns rather than inventing a navigation metric.
- Proportionality: what current consumer earns each module, mode, guard or extension point? Challenge hypothetical frameworks while preserving real recovery and identity rules.
- Evolutionary consequence: name a likely next change, identify files and invariants it touches, and explain what becomes easier or harder. One review cannot prove long-term cost.

Apply the deletion test: if removing an abstraction scatters needed complexity across callers, it may earn its place; if the complexity simply disappears, prefer deletion. A large deep module is not defective merely for its line count. For a derived summary controlling behavior, identify original facts, information lost, authority, consumer and consequence before proposing a correction.

Prefer a smallest coherent seam over project-wide locks, new permission layers or speculative adapters. Use native checks as supporting evidence. If an optional analyzer exists, preserve tool/rule/path/value/baseline scope. Never fabricate complexity deltas or convert a threshold crossing into a defect.

In planning, return required revisions, optional later changes and proof needs. In implemented review, name actual findings and likely next-change cost. Advisory strong/mixed/concerning labels may describe dimensions, but never aggregate them into a score.
