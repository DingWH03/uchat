import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import '../widgets/avatar_widget.dart';
import 'chat_screen.dart';

class AddGroupScreen extends ConsumerStatefulWidget {
  final String? initialGroupId;

  const AddGroupScreen({super.key, this.initialGroupId});

  @override
  ConsumerState<AddGroupScreen> createState() => _AddGroupScreenState();
}

class _AddGroupScreenState extends ConsumerState<AddGroupScreen> {
  late final TextEditingController _controller;
  GroupInfoItem? _preview;
  bool _loading = false;
  bool _joining = false;
  bool _requested = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _controller = TextEditingController(text: widget.initialGroupId ?? '');
    if ((widget.initialGroupId ?? '').isNotEmpty) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _lookup());
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  Future<void> _lookup() async {
    final id = int.tryParse(_controller.text.trim());
    if (id == null || id <= 0) {
      AppToast.error(context, context.tr('请输入有效的群组 ID'));
      return;
    }
    FocusScope.of(context).unfocus();
    setState(() {
      _loading = true;
      _error = null;
      _preview = null;
      _requested = false;
    });
    try {
      final info = await ref.read(chatRepositoryProvider).getGroupInfo(id);
      if (mounted) setState(() => _preview = info);
    } catch (e) {
      if (mounted) setState(() => _error = e.toString());
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _join(GroupInfoItem group) async {
    setState(() => _joining = true);
    try {
      await ref.read(chatRepositoryProvider).joinGroup(group.groupId);
      if (mounted) {
        setState(() => _requested = true);
        AppToast.success(context, context.tr('入群申请已提交'));
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _joining = false);
    }
  }

  void _openChat(GroupInfoItem group) {
    Navigator.of(context).pushReplacement(
      MaterialPageRoute(
        builder: (_) => ChatScreen(
          peerId: group.groupId,
          peerName: group.title,
          isGroup: true,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final contacts = ref.watch(contactsProvider).asData?.value;
    final preview = _preview;
    final isMember =
        preview != null &&
        (contacts?.groups.any((g) => g.groupId == preview.groupId) ?? false);
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('加入群聊'))),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          TextField(
            controller: _controller,
            keyboardType: TextInputType.number,
            textInputAction: TextInputAction.search,
            onSubmitted: (_) => _lookup(),
            decoration: InputDecoration(
              labelText: context.tr('群号'),
              hintText: context.tr('输入群号查找'),
              prefixIcon: const Icon(Icons.groups_outlined),
              suffixIcon: IconButton(
                tooltip: context.tr('查找'),
                onPressed: _loading ? null : _lookup,
                icon: const Icon(Icons.search),
              ),
            ),
          ),
          const SizedBox(height: 16),
          if (_loading) const LinearProgressIndicator(minHeight: 2),
          if (_error != null)
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Text(
                  _error!,
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              ),
            ),
          if (preview != null)
            Card(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  children: [
                    Row(
                      children: [
                        AvatarWidget(label: preview.title, radius: 28),
                        const SizedBox(width: 16),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                preview.title,
                                style: Theme.of(context).textTheme.titleMedium,
                              ),
                              const SizedBox(height: 4),
                              Text('${context.tr('群号')}: ${preview.groupId}'),
                              Text(
                                '${context.tr('群成员人数')}: ${preview.memberCount}',
                                style: Theme.of(context).textTheme.bodySmall,
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 16),
                    if (isMember)
                      SizedBox(
                        width: double.infinity,
                        child: FilledButton.icon(
                          onPressed: () => _openChat(preview),
                          icon: const Icon(Icons.chat_bubble_outline),
                          label: Text(context.tr('进入群聊')),
                        ),
                      )
                    else if (_requested)
                      SizedBox(
                        width: double.infinity,
                        child: FilledButton.tonalIcon(
                          onPressed: null,
                          icon: const Icon(Icons.hourglass_top),
                          label: Text(context.tr('等待管理员审批')),
                        ),
                      )
                    else
                      SizedBox(
                        width: double.infinity,
                        child: FilledButton.icon(
                          onPressed: _joining ? null : () => _join(preview),
                          icon: _joining
                              ? const SizedBox(
                                  width: 16,
                                  height: 16,
                                  child: CircularProgressIndicator(
                                    strokeWidth: 2,
                                  ),
                                )
                              : const Icon(Icons.group_add_outlined),
                          label: Text(context.tr('申请加入')),
                        ),
                      ),
                  ],
                ),
              ),
            ),
          const SizedBox(height: 24),
          Card(
            color: Theme.of(context).colorScheme.surfaceContainerHighest,
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Icon(Icons.tips_and_updates_outlined, size: 20),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Text(
                      context.tr('通过群号申请加入'),
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
