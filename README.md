# lazyollama
A simple UI of ollama client to search and pull model from remote, start ollama and run/delete model locally

## Features
- Search model from remote
- Pull model from remote
- Delete model locally
- Run model locally
- Delete model locally

## Layout

Default view - Remote tab:

├─Remote (tab)───Local (tab)───────────────────────────────────────────────────────────|
│  [user input]  <search button>                                                       │
│  model1    |   <description>         <download button>                               │
│  model2    |   <description>         <download button>                               │
│  model3    |   <description>         <download button>                               │
│  model4    |   <description>         <download button>                               │
│                                                                                      │
│                                                                                      │
│                                                                                      │
├──────────────────────────────────────────────────────────────────────────────────────|

Once a model is downloaded, it will appear in the Local tab and disappear from the Remote tab.

Local tab:
├─Remote (tab)───Local (tab)───────────────────────────────────────────────────────────|
│                                                                                      │
│  model1    |   <description>         <run button> <delete button>                    │
│  model2    |   <description>         <run button> <delete button>                    │
│  model3    |   <description>         <run button> <delete button>                    │
│  model4    |   <description>         <run button> <delete button>                    │
│                                                                                      │
│                                                                                      │
│                                                                                      │
├──────────────────────────────────────────────────────────────────────────────────────|

Model running tab:
├─Remote (tab)───Local (tab)─── Model chat(tab)────────────────────────────────────────|
│ chat 1                                                                               │
│ answer 1                                                                             │
│ chat 2                                                                               │
│ answer 2                                                                             │
│ <current input - multiple lines>                                                     │
│ <send button>                                                                        │
├──────────────────────────────────────────────────────────────────────────────────────|