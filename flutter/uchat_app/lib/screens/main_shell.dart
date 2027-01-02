import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import 'chats_tab.dart';
import 'contacts_tab.dart';
import 'profile_tab.dart';

/// 宽度 ≥ 此值时使用左侧 NavigationRail（否则底栏）。
const double _kRailBreakpoint = 840;

/// 仅图标侧栏宽度。
const double _kRailMinWidth = 56;

class _NavDest {
  final IconData icon;
  final IconData selectedIcon;
  final String label;

  const _NavDest({
    required this.icon,
    required this.selectedIcon,
    required this.label,
  });
}

const _destinations = [
  _NavDest(
    icon: Icons.chat_bubble_outline,
    selectedIcon: Icons.chat_bubble,
    label: '会话',
  ),
  _NavDest(
    icon: Icons.contacts_outlined,
    selectedIcon: Icons.contacts,
    label: '通讯录',
  ),
  _NavDest(icon: Icons.person_outline, selectedIcon: Icons.person, label: '我的'),
];

class MainShell extends ConsumerStatefulWidget {
  const MainShell({super.key});

  @override
  ConsumerState<MainShell> createState() => _MainShellState();
}

class _MainShellState extends ConsumerState<MainShell> {
  int _index = 0;
  String? _connectionState;

  String? _connectionBannerText() {
    switch (_connectionState) {
      case 'connecting':
        return context.tr('正在连接服务器…');
      case 'reconnecting':
        return context.tr('连接已断开，正在自动重连…');
      case 'auth_failed':
        return context.tr('登录状态已失效，请重新登录');
      case 'disconnected':
        return context.tr('与服务器的连接已断开');
      default:
        return null;
    }
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(eventStreamProvider, (prev, next) {
      next.whenData((event) {
        switch (event.kind) {
          case 'new_message':
            ref.invalidate(conversationsProvider);
            final active = ref.read(activeChatProvider);
            final sameChat =
                active != null &&
                active.peerId == event.peerId &&
                active.isGroup == event.isGroup;
            if (!sameChat && event.peerId != null && event.isGroup != null) {
              final msg = ref
                  .read(chatRepositoryProvider)
                  .parseEventMessage(event);
              final myId = ref.read(clientStateProvider).asData?.value.userId;
              if (msg != null && msg.senderId != myId) {
                final preview = msg.messageType == 'image'
                    ? context.tr('收到图片')
                    : msg.message;
                final mentioned = myId != null && msg.mentions.contains(myId);
                AppToast.info(
                  context,
                  mentioned ? context.tr('有人@你') : context.tr('新消息'),
                  detail: preview,
                );
              }
            }
          case 'message_updated':
          case 'sync_completed':
          case 'conversation_read':
            ref.invalidate(conversationsProvider);
          case 'contacts_updated':
            ref.invalidate(contactsProvider);
            ref.invalidate(friendRequestsProvider);
          case 'online':
          case 'offline':
            ref.invalidate(contactsProvider);
          case 'connection_state':
            setState(() {
              _connectionState = _connectionState == 'online'
                  ? null
                  : event.messageJson;
            });
        }
      });
    });

    final tabs = [const ChatsTab(), const ContactsTab(), const ProfileTab()];
    final bannerText = _connectionBannerText();
    final banner = bannerText == null
        ? null
        : Material(
            color: _connectionState == 'auth_failed'
                ? Theme.of(context).colorScheme.errorContainer
                : Theme.of(context).colorScheme.secondaryContainer,
            child: SafeArea(
              bottom: false,
              child: Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 16,
                  vertical: 8,
                ),
                child: Row(
                  children: [
                    Icon(
                      _connectionState == 'reconnecting'
                          ? Icons.sync_problem
                          : Icons.wifi_off,
                      size: 18,
                    ),
                    const SizedBox(width: 8),
                    Expanded(child: Text(bannerText)),
                  ],
                ),
              ),
            ),
          );

    return LayoutBuilder(
      builder: (context, constraints) {
        final wide = constraints.maxWidth >= _kRailBreakpoint;

        if (!wide) {
          return Scaffold(
            body: Column(
              children: [
                ?banner,
                Expanded(
                  child: IndexedStack(index: _index, children: tabs),
                ),
              ],
            ),
            bottomNavigationBar: NavigationBar(
              selectedIndex: _index,
              onDestinationSelected: (index) => setState(() => _index = index),
              destinations: [
                for (final d in _destinations)
                  NavigationDestination(
                    icon: Icon(d.icon),
                    selectedIcon: Icon(d.selectedIcon),
                    label: context.tr(d.label),
                  ),
              ],
            ),
          );
        }

        return Scaffold(
          body: Column(
            children: [
              ?banner,
              Expanded(
                child: Row(
                  children: [
                    NavigationRail(
                      selectedIndex: _index,
                      extended: false,
                      minWidth: _kRailMinWidth,
                      labelType: NavigationRailLabelType.none,
                      onDestinationSelected: (index) =>
                          setState(() => _index = index),
                      destinations: [
                        for (final d in _destinations)
                          NavigationRailDestination(
                            icon: Tooltip(
                              message: context.tr(d.label),
                              child: Icon(d.icon),
                            ),
                            selectedIcon: Tooltip(
                              message: context.tr(d.label),
                              child: Icon(d.selectedIcon),
                            ),
                            label: Text(context.tr(d.label)),
                          ),
                      ],
                    ),
                    const VerticalDivider(thickness: 1, width: 1),
                    Expanded(
                      child: IndexedStack(index: _index, children: tabs),
                    ),
                  ],
                ),
              ),
            ],
          ),
        );
      },
    );
  }
}
