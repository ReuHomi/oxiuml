# Mermaid bridge compatibility

No differences are allowed in the 76 checked-in reference models. The reference test compares complete JSON values without exclusions.

The adapter keeps Mermaid 12.0 bridge behavior where required by these fixtures: backtick token boundaries, omission of nested namespace location events, sequence participant types, and box spans that include `end`.

Outside the contract errors, diagnostics expose common token categories rather than promise exact Jison terminals or Jison locations. Merman remains the grammar authority, so its 12.3 behavior may differ on inputs outside the checked corpus.
