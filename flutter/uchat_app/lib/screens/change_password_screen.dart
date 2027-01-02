import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';

class ChangePasswordScreen extends ConsumerStatefulWidget {
  final int userId;

  const ChangePasswordScreen({super.key, required this.userId});

  @override
  ConsumerState<ChangePasswordScreen> createState() =>
      _ChangePasswordScreenState();
}

class _ChangePasswordScreenState extends ConsumerState<ChangePasswordScreen> {
  final _oldController = TextEditingController();
  final _newController = TextEditingController();
  final _confirmController = TextEditingController();
  bool _saving = false;

  Future<void> _save() async {
    if (_newController.text.length < 8) {
      AppToast.error(context, context.tr('密码长度至少为 8 位'));
      return;
    }
    if (_newController.text != _confirmController.text) {
      AppToast.error(context, context.tr('两次输入的新密码不一致'));
      return;
    }
    setState(() => _saving = true);
    try {
      await ref
          .read(chatRepositoryProvider)
          .changePassword(
            userId: widget.userId,
            oldPassword: _oldController.text,
            newPassword: _newController.text,
          );
      if (!mounted) return;
      AppToast.success(context, context.tr('密码已修改'));
      Navigator.pop(context);
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('修改失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  @override
  void dispose() {
    _oldController.dispose();
    _newController.dispose();
    _confirmController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('修改密码'))),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          TextField(
            controller: _oldController,
            obscureText: true,
            decoration: InputDecoration(
              labelText: context.tr('旧密码'),
              prefixIcon: const Icon(Icons.lock_outline),
            ),
          ),
          const SizedBox(height: 16),
          TextField(
            controller: _newController,
            obscureText: true,
            decoration: InputDecoration(
              labelText: context.tr('新密码'),
              prefixIcon: const Icon(Icons.lock_reset),
            ),
          ),
          const SizedBox(height: 16),
          TextField(
            controller: _confirmController,
            obscureText: true,
            decoration: InputDecoration(
              labelText: context.tr('确认新密码'),
              prefixIcon: const Icon(Icons.check_circle_outline),
            ),
          ),
          const SizedBox(height: 24),
          FilledButton(
            onPressed: _saving ? null : _save,
            child: _saving
                ? const SizedBox(
                    width: 18,
                    height: 18,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : Text(context.tr('确定')),
          ),
        ],
      ),
    );
  }
}
