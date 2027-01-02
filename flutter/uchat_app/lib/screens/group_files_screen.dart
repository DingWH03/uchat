import 'package:flutter/services.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';

class GroupFilesScreen extends ConsumerStatefulWidget {
  final int groupId;
  final String groupName;

  const GroupFilesScreen({
    super.key,
    required this.groupId,
    required this.groupName,
  });

  @override
  ConsumerState<GroupFilesScreen> createState() => _GroupFilesScreenState();
}

class _GroupFilesScreenState extends ConsumerState<GroupFilesScreen> {
  List<GroupFileItem> _files = [];
  bool _loading = true;
  String _filter = '';

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() => _loading = true);
    try {
      final files = await ref
          .read(chatRepositoryProvider)
          .getGroupFiles(groupId: widget.groupId, limit: 100);
      if (mounted) setState(() => _files = files);
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('加载失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _copyLink(GroupFileItem file) async {
    await Clipboard.setData(ClipboardData(text: file.url));
    if (mounted) AppToast.success(context, context.tr('链接已复制'));
  }

  Future<void> _delete(GroupFileItem file) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('删除')),
        content: Text(file.fileName),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: Text(context.tr('删除')),
          ),
        ],
      ),
    );
    if (confirmed != true) return;
    try {
      await ref
          .read(chatRepositoryProvider)
          .deleteGroupFile(widget.groupId, file.messageId);
      await _load();
      if (mounted) AppToast.success(context, context.tr('已删除群文件'));
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('删除失败'), detail: e.toString());
      }
    }
  }

  IconData _iconFor(String type) => switch (type) {
    'image' => Icons.image_outlined,
    'video' => Icons.video_library_outlined,
    'audio' => Icons.audio_file_outlined,
    _ => Icons.insert_drive_file_outlined,
  };

  @override
  Widget build(BuildContext context) {
    final q = _filter.trim().toLowerCase();
    final filtered = q.isEmpty
        ? _files
        : _files
              .where(
                (f) =>
                    f.fileName.toLowerCase().contains(q) ||
                    f.senderUsername.toLowerCase().contains(q),
              )
              .toList();
    return Scaffold(
      appBar: AppBar(title: Text('${context.tr('群文件')} · ${widget.groupName}')),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
            child: TextField(
              decoration: InputDecoration(
                hintText: context.tr('搜索群文件'),
                prefixIcon: const Icon(Icons.search),
                isDense: true,
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(24),
                ),
              ),
              onChanged: (value) => setState(() => _filter = value),
            ),
          ),
          if (_loading) const LinearProgressIndicator(minHeight: 2),
          Expanded(
            child: filtered.isEmpty
                ? Center(child: Text(context.tr(_loading ? '加载中…' : '暂无群文件')))
                : RefreshIndicator(
                    onRefresh: _load,
                    child: ListView.builder(
                      physics: const AlwaysScrollableScrollPhysics(),
                      itemCount: filtered.length,
                      itemBuilder: (context, index) {
                        final file = filtered[index];
                        final time = DateFormat('yyyy-MM-dd HH:mm').format(
                          DateTime.fromMillisecondsSinceEpoch(file.timestamp),
                        );
                        return ListTile(
                          leading: Icon(_iconFor(file.messageType)),
                          title: Text(
                            file.fileName,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                          ),
                          subtitle: Text(
                            '${file.senderUsername} · $time\n${file.url}',
                            maxLines: 3,
                            overflow: TextOverflow.ellipsis,
                            style: Theme.of(context).textTheme.bodySmall,
                          ),
                          isThreeLine: true,
                          trailing: PopupMenuButton<String>(
                            onSelected: (value) {
                              if (value == 'copy') _copyLink(file);
                              if (value == 'delete') _delete(file);
                            },
                            itemBuilder: (context) => [
                              PopupMenuItem(
                                value: 'copy',
                                child: Text(context.tr('复制链接')),
                              ),
                              PopupMenuItem(
                                value: 'delete',
                                child: Text(context.tr('删除')),
                              ),
                            ],
                          ),
                        );
                      },
                    ),
                  ),
          ),
        ],
      ),
    );
  }
}
