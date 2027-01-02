import 'package:file_selector/file_selector.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';

class ProfileEditScreen extends ConsumerStatefulWidget {
  const ProfileEditScreen({super.key});

  @override
  ConsumerState<ProfileEditScreen> createState() => _ProfileEditScreenState();
}

class _ProfileEditScreenState extends ConsumerState<ProfileEditScreen> {
  String? _avatarPath;

  @override
  void initState() {
    super.initState();
    _loadAvatar();
  }

  Future<void> _loadAvatar() async {
    final state = await ref.read(chatRepositoryProvider).getStateSnapshot();
    if (state.userId != null) {
      final path = await ref
          .read(chatRepositoryProvider)
          .getLocalAvatarPath(state.userId!);
      if (mounted) setState(() => _avatarPath = path);
    }
  }

  Future<void> _editUsername(String current) async {
    final controller = TextEditingController(text: current);
    final result = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('修改用户名')),
        content: TextField(
          controller: controller,
          decoration: const InputDecoration(border: OutlineInputBorder()),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, controller.text),
            child: Text(context.tr('保存')),
          ),
        ],
      ),
    );
    if (result != null && result.trim().isNotEmpty) {
      try {
        await ref.read(chatRepositoryProvider).updateProfile(result.trim());
        ref.invalidate(clientStateProvider);
        if (mounted) {
          AppToast.success(context, context.tr('用户名已更新'));
        }
      } catch (e) {
        if (mounted) {
          AppToast.error(context, context.tr('修改失败'), detail: e.toString());
        }
      }
    }
  }

  Future<void> _uploadAvatar() async {
    final file = await openFile(
      acceptedTypeGroups: const [
        XTypeGroup(
          label: 'Images',
          extensions: ['png', 'jpg', 'jpeg', 'webp'],
          mimeTypes: ['image/png', 'image/jpeg', 'image/webp'],
        ),
      ],
    );
    if (file == null) return;
    try {
      final repo = ref.read(chatRepositoryProvider);
      final bytes = await file.readAsBytes();
      await repo.uploadAvatar(file.name, bytes);
      await _loadAvatar();
      ref.invalidate(clientStateProvider);
      if (mounted) {
        AppToast.success(context, context.tr('头像已更新'));
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('上传头像失败'), detail: e.toString());
      }
    }
  }

  Future<void> _copyId(int userId) async {
    await Clipboard.setData(ClipboardData(text: '$userId'));
    if (mounted) AppToast.success(context, context.tr('已复制'));
  }

  @override
  Widget build(BuildContext context) {
    final stateAsync = ref.watch(clientStateProvider);
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('修改资料'))),
      body: stateAsync.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (e, _) => Center(child: Text('$e')),
        data: (state) {
          final username = state.username ?? context.tr('用户');
          final userId = state.userId;
          return ListView(
            padding: const EdgeInsets.all(16),
            children: [
              const SizedBox(height: 8),
              Center(
                child: AvatarWidget(
                  localPath: _avatarPath,
                  label: username,
                  radius: 48,
                ),
              ),
              const SizedBox(height: 12),
              Center(
                child: FilledButton.tonalIcon(
                  onPressed: _uploadAvatar,
                  icon: const Icon(Icons.photo_camera_outlined),
                  label: Text(context.tr('更换头像')),
                ),
              ),
              const SizedBox(height: 24),
              Card(
                child: Column(
                  children: [
                    ListTile(
                      leading: const Icon(Icons.badge_outlined),
                      title: Text(context.tr('用户名')),
                      subtitle: Text(username),
                      trailing: const Icon(Icons.chevron_right),
                      onTap: () => _editUsername(username),
                    ),
                    if (userId != null) ...[
                      const Divider(height: 1),
                      ListTile(
                        leading: const Icon(Icons.tag),
                        title: Text(context.tr('我的用户 ID')),
                        subtitle: Text('$userId'),
                        trailing: IconButton(
                          tooltip: context.tr('复制用户 ID'),
                          icon: const Icon(Icons.copy),
                          onPressed: () => _copyId(userId),
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            ],
          );
        },
      ),
    );
  }
}
