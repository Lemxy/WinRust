# Windows 11 File Explorer and WinRust Explorer

The reference is Windows 11 File Explorer with its current Home, Gallery, and archive support. Windows edition, build, installed providers, and account affect some commands. WinRust uses its own window and calls Windows for operations such as Properties, Share, drive mapping, and library management. [File Explorer help](https://support.microsoft.com/en-us/windows/file-explorer-in-windows-ef370130-1cca-9dc5-e0df-2f7416fe1cb1) · [File Explorer keyboard shortcuts](https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows-dcc61a57-8ff0-cffe-9796-cb9706c75eec)

## Home, navigation, and tabs

| File Explorer capability | Previous WinRust | WinRust in this build |
| --- | --- | --- |
| App in Start and an independent file browser | The standalone app was available in Express and Custom | **WinRust Explorer** opens from Start |
| Win+E with the WinRust bar installed | The hotkey recognized the optional shell replacement | The WinRust hotkey also finds the standalone app |
| A Home landing page | Home opened the profile folder | Home displays Quick access, Favorites, and Recent as groups |
| Quick access pins | Folder pins in the sidebar | Folder pins and standard folders also appear on Home |
| Automatically ranked frequent folders | Missing | The Home group uses explicit pins and standard folders |
| Favorite files | Missing | Add and remove files through the item menu or **More**. Files also have their own Favorites view |
| Recently opened local files | Missing | Recent includes the app’s open history and readable file links from Windows Recent |
| Hide, remove, and clear recent entries | Missing | More exposes those controls. They manage what WinRust displays |
| Office.com recents, work-account recommendations, and cloud favorites | Missing | Home covers local paths and recent shortcuts |
| Choose Home or This PC at startup | Missing | **Start in This PC** is in More |
| This PC page with local and mapped drives | Drives were listed in the sidebar | This PC opens a drive list. Free-space bars remain in the sidebar |
| Desktop, Documents, Downloads, Music, Pictures, Videos | Sidebar links | Available from the sidebar and Home |
| Back, Forward, Up, and Refresh | Present | Backspace follows history and Alt+Up opens the parent location |
| Address breadcrumbs and editing | Present | Alt+D also selects the address. Named locations can be entered into it |
| Navigation history dropdown and bidirectional breadcrumb subfolder menus | Partial | Back and forward maintain history. The address accepts a typed path |
| Open a folder selected by an application | Present | The existing ShellWindows integration opens or selects filesystem items |
| Tabs, close tabs, and Ctrl+Tab | Present | Ctrl+Shift+Tab reverses direction, Ctrl+1–9 selects a tab, and Ctrl+Shift+T reopens a closed tab |
| New window and close the last tab | Ctrl+N created a folder | Ctrl+N opens a window, Ctrl+Shift+N creates a folder, and Ctrl+W closes the last tab’s window |
| Drag tabs to reorder or detach them across windows | Missing | Drag tabs to reorder them or move one out into a new window. The tab menu also offers Move tab to new window. Dropping tabs into another existing window is absent |
| Tab overflow controls for very many tabs | Missing | The active tab and New tab button stay visible. The dropdown lists every tab |
| Folder tree expansion and collapse | Partial | The sidebar lists quick links and roots. The file list opens the folders below them |
| Libraries and merged member folders | Missing | Libraries read Windows library definitions. Standard media and document libraries are also offered when definitions are absent |
| Manage library membership | Missing | The library menu opens Windows’ Manage Library dialog for a library definition |
| Save into the library’s default folder, create new library definitions | Missing | Open a member folder to create or paste files |
| Network discovery and nearby computers | Direct network paths were supported | Open Network launches the Windows Network view |
| Map and disconnect network drives | Existing mappings were displayed | Network in More provides both Windows dialogs |
| Portable devices and WSL | Present | Existing Shell device browsing and WSL shortcuts remain available |
| Gallery with pictures grouped across locations | Missing | Gallery browses local Pictures and discoverable OneDrive Pictures folders with date ordering and thumbnails. It can decode common local image formats directly. Large galleries use a bounded scan |
| Gallery timeline, collection editing, and cloud photo feed | Missing | Gallery offers a local picture collection with the normal file controls |

## Views, previews, and properties

| File Explorer capability | Previous WinRust | WinRust in this build |
| --- | --- | --- |
| Details view with sortable columns | Present | Name, modified date, type, and size are shown. View can add created date, location, and availability |
| Extra-large, large, medium, and small icons | One thumbnail size | Four icon choices, with larger thumbnails generated in the background |
| List view | Missing | Available in View |
| Content view | Missing | Shows filename plus a second line for type, size, and date |
| Compact view | Missing | Compact Details is available in View |
| Tiles layout | Missing | Icon and Content views cover two common ways to browse richer file listings |
| Change icon size with Ctrl and the mouse wheel | Missing | Ctrl+wheel switches through list and icon sizes |
| Per-folder view and column templates | Partial | WinRust remembers each folder’s view mode and a separate Gallery view. Column visibility is shared across folders |
| Choose and reorder arbitrary property columns | Partial | View lets you choose from seven resizable columns. Arbitrary metadata columns and Explorer templates are absent |
| Sort by filename, modified date, type, size, direction | Present | Available from the headers and folder menu |
| Group by date | Present | Available in the folder menu |
| Group by name, type, size, or arbitrary metadata properties | Date groups only | Name, modified date, type, and size can group the list. Arbitrary properties are absent |
| Toggle file extensions | Extensions always showed in browser windows | View toggles file extensions. Editing a name exposes its extension |
| Hidden and protected system items | Hidden items toggle | Separate controls for hidden and protected system items |
| Detailed selection pane | Missing | Docked pane shows type, path, size, timestamps, and OneDrive availability when known |
| Preview pane | Hover previews for images and videos | Docked image, video thumbnail, text, and supported document previews. Text extractors and thumbnail providers depend on Windows and installed apps |
| Office/PDF interactive preview handlers and multimedia playback | Missing | The pane can show registered thumbnails or extractable text. Interactive previews and playback are absent |
| Open properties, permissions, advanced attributes, security, previous versions | Via Windows properties | The Properties command uses the installed Windows property sheets |
| OneDrive status badges and availability | Sidebar link | OneDrive availability is shown in the Details pane and an optional list column using file attributes |
| OneDrive online files, hydration, sharing links, version history | Partial through shell extensions | OneDrive commands can appear in the native context menu when its provider exposes them. WinRust previews avoid fetching online-only files |

## Search

| File Explorer capability | Previous WinRust | WinRust in this build |
| --- | --- | --- |
| Search from a dedicated field | Present | Ctrl+E, Ctrl+F, and F3 focus the field |
| Search this folder or this PC | One window used all reachable indexes, then a folder fallback | Searches the current folder by default. More offers all local drives and This PC searches drives |
| Filename and recursive folder search | Present | Searches run off the UI thread and can be cancelled by changing location or pressing Escape |
| Filter by name, extension, kind, path, size, and modified date | Missing in the file manager | The search box accepts typed filters. More shows syntax examples |
| Search text inside files | Missing | Bounded text reads and installed Windows IFilters for supported documents |
| Indexed search | Filename index via rust-search | Plain whole-drive name queries use reachable rust-search indexes. Unindexed drives are scanned |
| Full Advanced Query Syntax and indexed metadata | Missing | The implemented filters cover common file queries. Windows Search’s full query grammar, OCR, and semantic search are absent |
| Search history, saved searches, and Search Folders | Missing | Queries are repeatable in the search field. Persisted searches are absent |
| Search results sort and show source folders | Partial | Result rows are sorted and retain source folder paths |
| Search cloud-only locations and network indexes | Partial | Direct folder search can scan reachable folders. The app’s drive index and text scan do not query enterprise or cloud search services |

Examples are `ext:pdf kind:document`, `content:"quarterly report"`, `size:>10MB modified:week`, and `name:"project plan" scope:all`. Windows Search can index file contents and properties if the relevant filter is available. [Windows search indexing](https://support.microsoft.com/en-us/windows/search-indexing-in-windows-da061c83-af6b-095c-0f7a-4dfecda4d15a)

## File operations and integration

| File Explorer capability | Previous WinRust | WinRust in this build |
| --- | --- | --- |
| Cut, Copy, Paste, and file drag and drop | Present | Uses the system clipboard and Windows file operations for shell moves and deletion |
| Shift+drag move, Ctrl+drag copy, Alt+drag link | Partial | Modifier actions include move, copy, and shortcut creation |
| Copy as path | Available if a shell verb supplies it | Added direct command with Ctrl+Shift+C |
| Paste shortcut | Missing as a direct command | More and the folder menu create Windows shortcuts from the file clipboard |
| Duplicate via clipboard | Present | Copy and paste still use collision-safe naming |
| Select all, none, and invert selection | Select all | Adds Select none and Invert selection |
| Create folders and text documents | Present | Folder and text creation remain available. Other application-specific New templates are absent |
| Inline rename | Present | Names retain their real extension in the rename editor when extensions are hidden |
| Batch rename with numbering | Missing | The editor renames one selected item |
| Undo and redo | Shell operations could register with Windows | WinRust has per-window history for eligible renames and folder creation. It won’t overwrite a destination or remove a populated folder |
| Delete to Recycle Bin | Present through Windows | Uses the Shell recycle operation and shows failure. Recycle Bin restore and empty remain available |
| Shift+Delete | Missing as a first-class key | Permanently deletes on confirmation using Windows file operations |
| Recycle Bin sorting, columns, drag restore | Present in the WinRust bin window | Existing bin window and restore operations are available |
| Copy progress and cancellation | Present | Windows and WinRust file operation progress are used for their respective operations |
| Shared files and Nearby sharing | Provider-dependent context menus | Share opens the Windows share sheet with selected files or folders |
| Open with, Send to, custom shell extensions | Via native context menus | Context menus continue to use installed Windows extensions |
| Open Terminal and administrative consoles | Present | Available where the target folder supports those commands |
| ZIP browse, extract, and create | Present | ZIP remains browsable as a folder |
| 7z extract | Present | The existing 7z reader remains available |
| TAR and supported RAR extraction | Missing | Uses the Windows archive tool when installed |
| Create 7z, TAR, and compressed TAR | Missing | The item menu offers 7z, TAR, and TAR.GZ through Windows tar.exe |
| Browse all archive formats inside a tab | ZIP only | ZIP opens in a tab. Other supported formats use Extract here |
| Password prompts, per-format compression levels, and encrypted archive workflows | Partial or missing by format | Those advanced archive options are absent |
| Mount disc images and device-specific actions | Shell verbs when installed | Windows context menu commands handle supported items |
| Update after another app changes the current folder | Needed manual Refresh in browser windows | The displayed local folder updates automatically while preserving selected paths where possible. Refresh waits for address, search, and inline name entry to finish |
| Drive tools such as format, eject, BitLocker, and cleanup | Shell verbs or the WinRust disk tool | Native drive properties and installed extensions supply those actions |
| Device import, Home cloud recommendations, and Phone Link events | Partial portable browsing only | Portable devices can be browsed. Windows’ import and Phone Link workflows are separate |

Archive formats vary by Windows build. The app only offers the Windows archive commands when it finds the System32 archive tool. [Windows archive support](https://support.microsoft.com/en-us/windows/zip-and-unzip-files-8d28fa72-f2f9-712f-67df-f80cf89fd4e5) · [OneDrive Files On-Demand](https://support.microsoft.com/en-us/office/save-disk-space-with-onedrive-files-on-demand-for-windows-0e6860d3-d9f3-4971-b321-7092438fb38e)

## Keyboard, accessibility, and settings

| File Explorer capability | Previous WinRust | WinRust in this build |
| --- | --- | --- |
| Common Explorer shortcuts | Address, search, refresh, basic tab and file commands | Adds several Explorer shortcuts for panes, views, selection, and tabs |
| F6 and keyboard navigation in the sidebar | Missing | F6 cycles through the file list, navigation, editors, and focusable pane content |
| Screen readers and complete UI Automation | Partial native list and edit controls | Native controls remain accessible. The painted chrome and all custom navigation actions lack full Explorer-level UI Automation |
| Dark and light modes, DPI scaling | Present | Uses WinRust styles and scales the layout |
| System high contrast and automatic accessibility themes | Partial | Depends on WinRust style settings and Win32 control behavior |
| F11 | Missing | F11 toggles full screen and restores the previous window placement on exit |
| Full-screen hiding of app chrome | Missing | Full screen hides the title bar, command bar, navigation, and status line. F11 returns to the windowed layout |
| Folder Options and privacy settings | Separate marker options in menus | More and View expose startup, recents, layout, extensions, hidden items, and grouping options |

## Verification

The Windows x64 build was exercised under Wine. The checks covered fresh installation, updating from the previous WinRust Explorer package, launching from Start, and uninstalling. App checks covered Home collections, recent history, Gallery images, both docked panes, scoped search, view persistence, tab reordering and detaching, full screen, clipboard paths and shortcuts, undo and redo, and folder changes during address entry.

The file manager, ReShell, and installer suites recorded 96 passes, four ignored tests, and one failure. The existing administrator-console test also fails on the repository baseline under Wine when checking the working directory for a folder name with special characters.

Windows Share, network drive dialogs, OneDrive provider actions, native archive tooling, and registered third-party document filters still need verification on Windows 11. The comparison marks feature gaps across those integrations and the app’s own interface.
