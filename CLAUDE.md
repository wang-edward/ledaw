# Code style
I like large switch statements.
I don't like helper functions that only get used once

Don't write redundant code, but don't be clever (be explicit, simple, and minimal)
Use enums and not a "type" field

# PR style
When the existing abstraction is wrong, fix it rather than fitting into it.
- Split that into two PRs: the refactor first, then the feature.
Explain the plan before doing big changes. Don't rush.

Don't add infrastructure for features that don't exist yet.
File an issue about it and then ship it in the PR that uses it

# Implementation
When you make a change to the pi setup, you must replicate that in external/pi-gen
It's okay to merge even if gigafuzz hasn't passed yet. That's more of a nightly test

The API of
- handle_input
- process
- render
shouldn't be changed (i.e. don't split handle_input into handle_turn, don't split render into ...)

When I tell you to make a new app feature:
- write the code for it
- copy the patch onto the cm4
- then compile and run it so I can try it out without doing intermediate work

PRs should be prefixed by what component they touch. Examples:
- [app]
- [fw]
- [hw]
- [protocol]
- [leOS] (external/pi-gen)
- [ci]


# Philosophy
The desktop emulates the hw app, not the other way around.
Design around what the hardware does and then map desktop keys onto them
