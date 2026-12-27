import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../providers/app_providers.dart';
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
  _NavDest(
    icon: Icons.person_outline,
    selectedIcon: Icons.person,
    label: '我的',
  ),
];

class MainShell extends ConsumerStatefulWidget {
  const MainShell({super.key});

  @override
  ConsumerState<MainShell> createState() => _MainShellState();
}

class _MainShellState extends ConsumerState<MainShell> {
  int _index = 0;

  @override
  Widget build(BuildContext context) {
    ref.listen(eventStreamProvider, (prev, next) {
      next.whenData((event) {
        switch (event.kind) {
          case 'new_message':
          case 'sync_completed':
          case 'conversation_read':
            ref.invalidate(conversationsProvider);
          case 'contacts_updated':
            ref.invalidate(contactsProvider);
        }
      });
    });

    final tabs = [
      const ChatsTab(),
      const ContactsTab(),
      const ProfileTab(),
    ];

    return LayoutBuilder(
      builder: (context, constraints) {
        final wide = constraints.maxWidth >= _kRailBreakpoint;

        if (!wide) {
          return Scaffold(
            body: IndexedStack(
              index: _index,
              children: tabs,
            ),
            bottomNavigationBar: NavigationBar(
              selectedIndex: _index,
              onDestinationSelected: (index) => setState(() => _index = index),
              destinations: [
                for (final d in _destinations)
                  NavigationDestination(
                    icon: Icon(d.icon),
                    selectedIcon: Icon(d.selectedIcon),
                    label: d.label,
                  ),
              ],
            ),
          );
        }

        return Scaffold(
          body: Row(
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
                        message: d.label,
                        child: Icon(d.icon),
                      ),
                      selectedIcon: Tooltip(
                        message: d.label,
                        child: Icon(d.selectedIcon),
                      ),
                      label: Text(d.label),
                    ),
                ],
              ),
              const VerticalDivider(thickness: 1, width: 1),
              Expanded(
                child: IndexedStack(
                  index: _index,
                  children: tabs,
                ),
              ),
            ],
          ),
        );
      },
    );
  }
}
