# Spec Delta

## REMOVED Requirements

### Requirement: Submitted heads and open combinations are fetchable by every host
**Reason**: sluice host keeps a submitted head and a combination in its
own clone, and pushes one only when another machine builds it
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 16). A head or a combination on the remote is no longer a part of a
branch's records.
**Migration**: The capability `remote-heads-and-combinations` holds when
a head and a combination are pushed and removed. A head and a
combination an older sluice pushed stay under the same refs, and a round
removes each once nothing needs it.
