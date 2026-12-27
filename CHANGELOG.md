# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 0.6.4 — Win+X 的 PowerShell 开在新终端里

### Changed

- Win+X 菜单里的“Windows PowerShell”和“Windows PowerShell (管理员)”现在打开的是 Windows Terminal（带标签页的那个），不再是蓝色的旧版控制台窗口。
- 没装 Windows Terminal 的电脑上，这两项仍然打开原来的控制台，不会变成打不开。
- 菜单上的文字没有变，16 种语言的文件未改动。

## 0.6.3 — AI 用量支持 WorkBuddy

### New

- “AI 额度”面板现在多了一个 WorkBuddy 账号：最近一周的每个会话各占一条，条的名字就是会话标题，长度是它的上下文窗口已经用了多少。
- 设置 → AI 额度里多了一个 WorkBuddy 开关，可以单独关掉这一项；账号列表里也可以把它放到栏上、留在面板里或隐藏。

### Changed

- 只读 `~/.workbuddy/workbuddy.db` 的 `session_usage` 与 `sessions` 两张表（只读打开并带忙等待，绝不写入）。已删除的会话、后台自动化任务和超过一周的旧会话不显示；同一标题的会话只留最新的一条。
- WorkBuddy 的套餐总额和积分余额在它的登录态后面，本机没有留下，所以这里不做任何猜测，也不去碰它的登录信息。面板里显示的只有它自己写下来的上下文占用。
- 没有新增文案，16 种语言的文件未改动。

## 0.6.2 — AI 栏支持 WorkBuddy

### New

- AI 栏与 AI 总览现在认识 WorkBuddy：正在运行的会话会出现在中央胶囊和 AI 总览里，显示标题、所在项目、轮次、步数和还没返回的工具调用。
- WorkBuddy 问的问题（`AskUserQuestion`）在它还没作答时会显示在卡片上，题干和选项都能看到；点“打开”回到 WorkBuddy 里那个会话作答。
- 设置 → 通知里的可用性检测和说明已包含 WorkBuddy。

### Changed

- WorkBuddy 的状态只从它自己的记录里读：`workbuddy.db` 只读打开并带忙等待，`projects/*/<会话>.jsonl` 转录逐行解析并跳过看不懂的行。没有任何写入，也不经过它的界面以外的东西。
- `prewarm` 进程、已删除的会话、后台自动化任务和超过三天的旧会话不会出现在栏里；状态说在工作、但已经没有进程且 15 分钟没更新的会话也不会一直显示为“工作中”。
- 新增文案已补进全部 16 种语言。

## 0.6.1 — 上游 0.6.0 合并版

### New

- 合并上游 v0.6.0：支持 16 种语言（英语、捷克语、德语、西班牙语、法语、意大利语、匈牙利语、波兰语、葡萄牙语、越南语、土耳其语、俄语、日语、韩语、简体中文、繁体中文），并同步上游新增的“显示桌面”按钮、游戏内 Win/Alt+Tab、Win+N、Ctrl+Win+V、Ctrl+Esc、Claude 应用额度来源、剪贴板清空与行操作、最小化窗口预览、下载校验等全部功能与修复。
- 保留本地全部自定义：完整中文界面与本地新增文案翻译、AI 栏（T3 Code / DeepSeek Harness / MiniMax Code，含问题作答与 DSH 时间线分段进度条）、最安静电源模式、Win+X 玻璃系统菜单、Win+R 运行面板、Win+N/W/D/M 快捷键、开机等待器与高权限自启、管理员应用在前的输入修复、Win+Ctrl+←/→/D 虚拟桌面修复。
- 本地新增文案已补进上游全部语言文件：简体中文、繁体中文和波兰语提供翻译，其余语言暂回退为英文；AI 栏的数量词也已补齐简中、繁中与波兰语。

### Changed

- 源码基线从 v0.5.0 更新到上游 v0.6.0；本地 v0.5.11 状态保存在 `local-v0.5.11` 分支快照中。
- 上游把翻译文件重构为 `crates/core/src/lang/*.txt`；本地 `zh.txt` 的文案并入 `lang/zh-cn.txt` 与 `lang/zh-tw.txt`。

## 0.6.0

### New

- Smooth speaks 16 languages: English, Czech, German, Spanish, French, Italian, Hungarian, Polish, Portuguese, Vietnamese, Turkish,
  Russian, Japanese, Korean, and Chinese in both ways of writing. It follows the language of Windows, or the one you choose under
  Settings → General.
- "Dentist tomorrow 3pm" works in all of them, and so does a timer. Smooth also understands the languages of the keyboards you have
  installed.
- A button in the corner shows the desktop, and a second click brings your windows back. Turn on "Show desktop" under Settings → Bar →
  Islands. It can be dragged along the bar like the others.
- Win and Alt+Tab can open Smooth in full-screen games too. They follow what you chose under Settings → Shortcuts.
- Win+N opens the notifications, Win+Ctrl+V the volume of each app, and Ctrl+Esc opens Start.
- The clipboard list has a button that clears everything you did not keep, and buttons to copy, keep and delete on the chosen row.
- The limits of Claude can come from the Claude app, without Claude Code. Choose it under Settings → AI limits.
- A click on the cover or the title of a song opens its player.
- Alt+Tab shows a picture of minimized windows.
- Your own events count down in the pill, not only those from calendar links.
- The list of Wi-Fi networks has a button to look again.
- Every download comes with a checksum and a proof that it was built from the public code.

### Better

- The settings stay open next to other windows, so you can look something up while you change them.
- Login codes from notifications are not written to the disk, unless you keep one. Those that older versions kept there are removed.
- Notifications are read only while something shows them, and only when there are new ones.
- The bars of the player follow the music, also when it is quiet or plays on another output.
- Live wallpapers keep moving while a panel is open.
- Panels leave the disks and the power settings alone until something shows them, so they open faster.
- Search finds names with more accents without typing them, and knows more kinds of web addresses.
- Chinese, Japanese and Korean text is drawn inside the field while you compose it.
- Removing Smooth leaves nothing behind that it added elsewhere.
- The language no longer depends on your region. With Windows in English, Smooth is in English.

### Fixed

- The Start menu of Windows should no longer open together with ours. That happened with games like Counter-Strike 2, on a busy PC, and
  next to PowerToys. If it still does for you, tell us in which game.
- Start opens only when Win was pressed alone, not after a longer shortcut.
- The taskbar of Windows hides also when Smooth starts before it. A restart of Explorer is no longer held up, and icons in the background
  come back after it.
- With space reserved for the bar, windows end where it begins again.
- The bar stays while the menu of an icon in the background is open. Their menus open next to them, and a double click reaches them.
- Notifications of Windows make their sound again.
- Smooth joins WPA3 and older WPA networks, and keeps a saved network when joining fails.
- The brightness of a laptop screen is right on battery, and quick settings notice the charger and waking up.
- Previews of windows come back after the graphics driver was reset.
- A window closed in Alt+Tab no longer leaves a gap, and a last row that is not full stands in the middle.
- "Draw on it" opens the picture in newer versions of the Snipping Tool.
- Space on a button no longer types a space into the search field as well.
- Cleared notifications stay cleared.
- The pill names only programs that really use the microphone.
- The limits of Codex come from the newest session of the account you use.
- Events that repeat once a quarter, every two weeks or on extra dates show on the right days.
- Login codes that look like a year are found, and telephone numbers are not taken for one.
- The calculator reads 5,000 as five thousand, and a price is no longer taken for a time.
- A copy of more than 500 files is kept whole.
- "Run as administrator" keeps what a shortcut hands to its program.
- Steam games are in Start once, not twice.

More than fifty people made this version. For the languages, thank you @AlexBrin, @ltwpzhg3794-cmyk, @NikolaJyun, @giorno3247, @nazunamoe,
@networkchannel, @pavelsiller, @ardakrt, @aquirozdev, @DeadforKen, @miguepaintball, @VitorAf0nso, @luh3o, @recn1, @23xjzjdfqif123175,
@Carpethuret and @Taekominami! For everything else, thank you @4i8, @9050nasser, @AakashMutum, @adityasinha-4real, @akashsaladi,
@benoitzelsmann, @BlackSoul1337, @CJKaufman, @cremedebacuri, @Danielxpj, @daviddimi, @demacrook, @DizaDesire, @dxrk666, @fransobral,
@GOLDSTEALTH, @Hasher95, @Incognito391, @Istiak-ahamed, @lemon079, @lunar-me, @mirpri, @MMETehrani, @Normolo, @p4c1f1cu5, @pyrosensei,
@RevKM, @rudycelekli, @saltlake002, @ssh-gaurav, @uqruu8, @vijaydotin, @vladimirdeynichenko, @VoolFI71, @webtools-dotcom, @X1nDi, @Xiasts,
@yrCodem, @yuvrajsarvaiya505-lgtm, @damian5602, @melkor2193 and @brnmadalena, and everyone who wrote down what went wrong!

## 0.5.11

### New

- **DSH 时间线进度**：顶栏问候胶囊（“早上好，Charles”）在 DeepSeek Harness 工作时，除会话标题与当前步骤外，还显示 DSH 时间线插件当前活动任务树的**分段进度条和百分比**。进度按与 DSH Timeline 插件相同的任务权重与完成步数计算，分段区分已完成、进行中、待开始与已阻塞/暂停。
- 点开胶囊后的 **AI 总览** 卡片中，每张 DSH 卡片增加时间线标题、百分比与分段进度条；未启用时间线插件或没有任务树时保持原样。

### Fixed

- **Ctrl+Windows+方向键 / Ctrl+Windows+D 失效**：Smooth 为接管托盘图标而注册了同名的 `Shell_TrayWnd` 托盘宿主，Explorer 处理虚拟桌面快捷键时会找到它而不是真正的任务栏，导致 `Win+Ctrl+←/→` 无法切换桌面、`Win+Ctrl+D` 无法新建桌面。现在 Smooth 接管任务栏时自己响应这两组快捷键，在独立的单线程 COM 工作线程中直接调用 Windows 11 的虚拟桌面 Shell 接口完成切换和新建，托盘图标功能不受影响。
- Windows 键组合判断现在同时识别通用 Ctrl 键值与左右 Ctrl，避免在只报告泛型 Ctrl 时把 `Ctrl+Win+D` 误判为 `Win+D`。

## 0.5.8

### Fixed

- **开机等待器漏启动 Smooth**：等待器自身也是 `smooth.exe`（`--boot-waiter`），原先的“是否已运行”判断把它自己当成 Smooth，导致只启动了 Pane。现在按 PID 排除等待器自身，剩余的 `smooth.exe` 才视为 Smooth 已在运行。

## 0.5.7

### New

- **开机等待器**：新增 `Smooth Boot`（SYSTEM）任务，系统启动时运行 `smooth.exe --boot-waiter`。等待器在后台检测到用户登录桌面后，以最高权限启动 Smooth 与 Pane，并常驻处理之后的每次注销/重新登录；本机开启了快速启动（关机再开不触发启动任务），因此等待器同时带有登录触发器兜底。
- Smooth 改由无触发器的 `Smooth Elevated` 任务以最高权限启动，旧的登录任务 `Smooth` 会被自动迁移；手动以普通权限启动时仍会转交最高权限实例。安装/更新时先停止占用程序的等待器，完成后再恢复。

## 0.5.6

### Fixed

- **Win+D / Win+M / Win+Shift+M**：`Shell.Application` 的 `ToggleDesktop` / `MinimizeAll` 在 Windows 11 隐藏原生任务栏后会返回成功但实际不执行。现在直接回放带 Smooth 标记的原生快捷键，不再依赖这个不可靠的 COM 路径；标记会让 Smooth 的钩子忽略回放事件，避免循环。
- **管理员应用在前台时 Win 键失效**：DeepSeek Harness 以管理员权限运行时，登录自启的普通权限 Smooth 收不到低级键盘钩子（UIPI 限制），导致 Win 键打开原生开始菜单、拖拽到高权限应用的截图等操作失效。开机自启改为“登录时以最高权限运行”的计划任务（无 UAC 弹窗）；手动以普通权限启动时也会通过该任务转交启动，任务创建失败才回退到原来的 Run 项。

## 0.5.5

### New

- **AI 栏**：有 AI 正在工作时，中央问候胶囊显示它的状态；点击打开 **AI 总览**，集中显示 DeepSeek Harness 与 MiniMax Code 的任务、等待回答的问题、当前轮次/步数和累计步数。每张卡片都能直接打开对应 Agent。
- DeepSeek Harness 的待答问题会显示题干、说明和选项。标记为 `continued` 的单个问题可在 Smooth 中直接点选项，或输入文字后发送；回答通过 Harness 自己的本地 API 提交。多问题、多选以及仍由 Harness 窗口持有的问题显示原因并一键打开原应用作答。
- MiniMax Code 的待答问卷从本机数据库读取并显示题干与选项。MiniMax Code 目前没有可供外部程序调用的回答接口，因此它的问卷在 Smooth 中展示并跳转到应用内回答。
- **电源模式 → 最安静**：启用 Windows 最佳能效，并将当前电源方案的处理器最大状态压到 35%、最小状态设为 5%；切换离开或切换方案时恢复原来的处理器设置。风扇转速由联想固件控制，Smooth 不直接写风扇。

## 0.5.4

### New

- Win+R：打开 Smooth 的“运行”面板，可输入程序名、路径、文件夹、URL 或带参数的命令；Enter 运行，Esc 关闭，再按 Win+R 收起。
  Win+X 菜单里的“运行”也改为打开这个面板。
- Win+N：打开 Smooth 主面板的“通知”页（同时显示日历）；再按一次 Win+N 收起。
- Win+W：打开 Smooth 主面板（小组件/主面板入口）；再按一次收起。
- Win+D：显示桌面/恢复窗口；Win+M：最小化所有窗口；Win+Shift+M：恢复最小化的窗口。
  这三项通过 Windows Shell 的 ToggleDesktop / MinimizeAll / UndoMinimizeALL 执行，失败时回放原快捷键给 Windows。
- 设置 → 快捷键的“全部快捷键”列表加入 Win+R、Win+N、Win+W、Win+D、Win+M。

### Fixed

- Win+X 的系统快捷菜单改为与其它键盘面板一致的胶囊锚点；再次按 Win+X 收起（0.5.3 已修，此处一并记录）。

## 0.5.3

### Fixed

- Win+X 的快捷菜单改为从栏中央的胶囊（问候语所在的位置）向上展开，与其它键盘面板的锚点一致，不再固定在屏幕左下角。
- 再次按 Win+X 会收起已经打开的 Win+X 菜单；菜单未能显示时仍通过回放把 Win+X 交还 Windows 原生。

## 0.5.2 — 简体中文本地分支

### New

- 简体中文界面：界面文案、日期/星期/月份、数量词和提示语全部中文化；Settings → General → Language 增加“简体中文”，
  系统语言为中文时“Automatic”也会自动选择中文。
- 通知页的 Agents：除 T3 Code 外，还读取 DeepSeek Harness（会话状态缓存）和 MiniMax Code（runtime-state.sqlite）的线程状态；
  “需要时”与“完成时也提醒”对三个来源都生效，消息胶囊会显示来源应用图标。
- Win+X：Smooth 自己的玻璃风格系统快捷菜单，按 Windows 原生 Win+X 快捷方式实现——桌面；运行、搜索、文件资源管理器、
  控制面板、任务管理器；Windows PowerShell、Windows PowerShell（管理员）、计算机管理、磁盘管理、网络连接、设备管理器、
  系统、事件查看器、电源选项、移动中心、应用和功能；以及“关机或注销”子菜单。
  仅在 Smooth 正在运行且能显示菜单时接管；未运行、关闭 Windows 键接管、游戏让位或菜单弹不出时，Win+X 回到 Windows 原生菜单。

### Changed

- 版本号 0.5.0 → 0.5.2（本地分支）。
- 本分支的配置关闭上游更新检查（general.updates = false），避免官方英文版覆盖本地改动。

### Known limits

- DeepSeek Harness 桌面端只把工作轮次、待回答问题与标题写入状态缓存；待审批和失败没有可读的落盘字段，
  因此 DSH 只区分“工作中 / 等待你的回答 / 完成”，审批等待按“工作中”显示。
- 点击 DSH / MiniMax Code 的代理通知会把对应应用带到前台（dsh://open、minimax-cn://open），不能像 T3 Code 那样精确跳到某个会话。
- MiniMax Code 的“等待你的回答”来自 questionnaire_requests（未回答且未关闭）；其子任务状态会汇总到所属主会话。

## 0.5.0

### New

- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 32 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent can be the one of Windows. That also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks. Changing a colour or a size no
  longer takes you back to the top of the page.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Alt+Tab goes to the previous window even when the pointer lies over another one.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you @yanexx01, @W4L0KI, @marotherwise, @ardakrt, @till-tus,
@AetherLapse, @usopp-sama, @VitorAf0nso, @desmonub, @juminai, @MihCWats, @samu-el, @Kukzze, @yrCodem, @uqruu8, @arex6240,
@Jnyananjan, @dlndaii, @n3vzery, @electr0x0 and everyone who wrote down what went wrong!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
