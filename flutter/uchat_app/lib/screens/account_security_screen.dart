import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import 'change_password_screen.dart';
import 'devices_screen.dart';

class AccountSecurityScreen extends StatelessWidget {
  final int userId;

  const AccountSecurityScreen({super.key, required this.userId});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('账号与安全'))),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Card(
            child: Column(
              children: [
                ListTile(
                  leading: const Icon(Icons.lock_outline),
                  title: Text(context.tr('修改密码')),
                  trailing: const Icon(Icons.chevron_right),
                  onTap: () => Navigator.of(context).push(
                    MaterialPageRoute(
                      builder: (_) => ChangePasswordScreen(userId: userId),
                    ),
                  ),
                ),
                const Divider(height: 1),
                ListTile(
                  leading: const Icon(Icons.devices_outlined),
                  title: Text(context.tr('设备管理')),
                  trailing: const Icon(Icons.chevron_right),
                  onTap: () => Navigator.of(context).push(
                    MaterialPageRoute(builder: (_) => const DevicesScreen()),
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
