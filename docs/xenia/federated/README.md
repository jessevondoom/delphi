# Xenia's federated tier: pool to pool, and org to pool

The federated tier is the signed, trust-bearing exchange between installs: records an operator publishes to a shared store, and org bundles. It is unchanged by the local tier: the store is untrusted, the roster is the root of trust, humans sign, and nothing exceeds $L_2$. Back to the [Xenia overview](../README.md).

## Read

| For | Read |
| :-- | :-- |
| joining, running or recovering the org's signed memory store | the [Xenia operator guide](../../guides/xenia-operator.md), or `delphi xenia help` |
| sharing knowledge, skills and goals as a bundle | [Org bundles](../../guides/org-bundles.md) and [Building a bundle with an operator](../../guides/building-a-bundle.md) |
| the trust model | [`specs/011`](../../../specs/011-xenia-trust-model.md) |
| the record format | [`specs/012`](../../../specs/012-xenia-record-schema.md) and [`schemas/xenia-record.schema.json`](../../../schemas/xenia-record.schema.json) |
| bundles and their trust | [`specs/022`](../../../specs/022-xenia-sharing-overview.md) to [`027`](../../../specs/027-bundle-authoring-distribution-and-evaluation.md) |

A record is believed for its signatures, never for its content, and an org's record never becomes always-loaded without local ratification (011 §5, §7). A record with no valid signature is $L_0$, never "local".
