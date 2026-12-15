---
section: Fixed
---
- **A large new document no longer knocks a good keyword match out of search results** (spec 004 §7): each keyword ranking now gives the fusion its best 200 candidates instead of 50. Before, adding a long spec shifted the word statistics enough to push a passage just past the 50th place in one ranking, and it lost that ranking's whole share of its score. Ties now come back in a fixed order. Hybrid and reranked results measured the same or slightly better on the repository's golden set; the vector ranking's own limit is unchanged.
