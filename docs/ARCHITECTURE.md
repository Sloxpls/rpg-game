# Architecture

game_app validates the window settings and selected area before opening the window. WorldPlugin creates Block entities during Startup and requests the Sandbox state. The engine applies that transition at its next state transition schedule.

SimulationPlugin attaches bodies in PreUpdate. PresentationPlugin attaches shared material handles and meshes in Update. Both consume Added<Block> independently. Avian owns dynamic transforms after initialization. Leaving Sandbox despawns area members. Re-entering with a different area is future work.

See [decision 001](decisions/001-plugins.md).
