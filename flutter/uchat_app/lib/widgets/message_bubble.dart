import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import 'package:intl/intl.dart';

import '../models/social_models.dart';
import '../src/rust/api/api.dart';
import 'avatar_widget.dart';

class MessageBubble extends StatelessWidget {
  final ChatMessageDto message;
  final bool isMine;
  final String? avatarPath;
  final String? senderName;
  final String? replyPreview;
  final bool mentionedMe;
  final List<ReactionGroupItem> reactions;
  final void Function(String emoji)? onReactionTap;

  const MessageBubble({
    super.key,
    required this.message,
    required this.isMine,
    this.avatarPath,
    this.senderName,
    this.replyPreview,
    this.mentionedMe = false,
    this.reactions = const [],
    this.onReactionTap,
  });

  @override
  Widget build(BuildContext context) {
    final time = DateTime.fromMillisecondsSinceEpoch(message.timestamp.toInt());
    final timeStr = DateFormat.Hm().format(time);
    final colorScheme = Theme.of(context).colorScheme;

    final bubbleColor = mentionedMe && !isMine
        ? colorScheme.tertiaryContainer
        : isMine
        ? colorScheme.primaryContainer
        : colorScheme.surfaceContainerHighest;

    final alignment = isMine
        ? CrossAxisAlignment.end
        : CrossAxisAlignment.start;

    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Row(
        mainAxisAlignment: isMine
            ? MainAxisAlignment.end
            : MainAxisAlignment.start,
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          if (!isMine) ...[
            AvatarWidget(
              localPath: avatarPath,
              label: senderName ?? '${message.senderId}',
              radius: 16,
            ),
            const SizedBox(width: 8),
          ],
          Flexible(
            child: Column(
              crossAxisAlignment: alignment,
              children: [
                if (!isMine && senderName != null)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 4, left: 4),
                    child: Text(
                      senderName!,
                      style: Theme.of(context).textTheme.labelSmall,
                    ),
                  ),
                Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 14,
                    vertical: 10,
                  ),
                  decoration: BoxDecoration(
                    color: bubbleColor,
                    borderRadius: BorderRadius.only(
                      topLeft: const Radius.circular(16),
                      topRight: const Radius.circular(16),
                      bottomLeft: Radius.circular(isMine ? 16 : 4),
                      bottomRight: Radius.circular(isMine ? 4 : 16),
                    ),
                  ),
                  child: Column(
                    crossAxisAlignment: alignment,
                    children: [
                      if (replyPreview != null) ...[
                        Container(
                          width: double.infinity,
                          margin: const EdgeInsets.only(bottom: 6),
                          padding: const EdgeInsets.symmetric(
                            horizontal: 8,
                            vertical: 4,
                          ),
                          decoration: BoxDecoration(
                            color: colorScheme.surface.withValues(alpha: 0.6),
                            borderRadius: BorderRadius.circular(8),
                            border: Border(
                              left: BorderSide(
                                color: colorScheme.primary,
                                width: 3,
                              ),
                            ),
                          ),
                          child: Text(
                            replyPreview!,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: Theme.of(context).textTheme.bodySmall,
                          ),
                        ),
                      ],
                      _buildContent(context, colorScheme),
                      if (reactions.isNotEmpty)
                        Padding(
                          padding: const EdgeInsets.only(top: 6),
                          child: Wrap(
                            spacing: 4,
                            runSpacing: 4,
                            children: [
                              for (final reaction in reactions)
                                InkWell(
                                  borderRadius: BorderRadius.circular(12),
                                  onTap: onReactionTap == null
                                      ? null
                                      : () => onReactionTap!(reaction.emoji),
                                  child: Container(
                                    padding: const EdgeInsets.symmetric(
                                      horizontal: 6,
                                      vertical: 2,
                                    ),
                                    decoration: BoxDecoration(
                                      color: colorScheme.surface,
                                      borderRadius: BorderRadius.circular(12),
                                      border: Border.all(
                                        color: colorScheme.outlineVariant,
                                      ),
                                    ),
                                    child: Text(
                                      '${reaction.emoji} ${reaction.userIds.length}',
                                      style: Theme.of(
                                        context,
                                      ).textTheme.labelSmall,
                                    ),
                                  ),
                                ),
                            ],
                          ),
                        ),
                      const SizedBox(height: 4),
                      Text(
                        timeStr,
                        style: Theme.of(context).textTheme.labelSmall?.copyWith(
                          color: colorScheme.outline,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
          if (isMine) const SizedBox(width: 8),
        ],
      ),
    );
  }

  Widget _buildContent(BuildContext context, ColorScheme colorScheme) {
    final type = message.messageType;
    final value = message.message;
    final isHttp = value.startsWith('http://') || value.startsWith('https://');
    if (type == 'image' && isHttp) {
      return ClipRRect(
        borderRadius: BorderRadius.circular(10),
        child: _buildThumbnailOrOriginal(context, value),
      );
    }
    if (type == 'video' && isHttp) {
      return ClipRRect(
        borderRadius: BorderRadius.circular(10),
        child: Stack(
          alignment: Alignment.center,
          children: [
            _buildThumbnailOrOriginal(
              context,
              value,
              fallbackIcon: Icons.video_file,
            ),
            Container(
              decoration: const BoxDecoration(
                color: Color(0x66000000),
                shape: BoxShape.circle,
              ),
              padding: const EdgeInsets.all(8),
              child: const Icon(Icons.play_arrow, color: Colors.white),
            ),
          ],
        ),
      );
    }
    if (type != 'text' && type.isNotEmpty) {
      final icon = switch (type) {
        'video' => Icons.video_file,
        'audio' => Icons.audio_file,
        'image' => Icons.image,
        _ => Icons.insert_drive_file,
      };
      return Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 28),
          const SizedBox(width: 8),
          Flexible(
            child: Text(
              type == 'file' ? '${context.tr('文件')}: $value' : value,
              overflow: TextOverflow.ellipsis,
              maxLines: 3,
            ),
          ),
        ],
      );
    }
    return Text(value);
  }

  String _thumbnailUrl(String url) {
    final queryIndex = url.indexOf('?');
    final base = queryIndex >= 0 ? url.substring(0, queryIndex) : url;
    final suffix = queryIndex >= 0 ? url.substring(queryIndex) : '';
    final slash = base.lastIndexOf('/');
    final dot = base.lastIndexOf('.');
    if (dot > slash) {
      return '${base.substring(0, dot)}_thumb.jpg$suffix';
    }
    return '${base}_thumb.jpg$suffix';
  }

  Widget _buildThumbnailOrOriginal(
    BuildContext context,
    String url, {
    IconData fallbackIcon = Icons.broken_image,
  }) {
    final placeholder = Container(
      width: 220,
      height: 140,
      color: Colors.black12,
      alignment: Alignment.center,
      child: Icon(fallbackIcon, size: 36),
    );
    return Image.network(
      _thumbnailUrl(url),
      width: 220,
      fit: BoxFit.cover,
      errorBuilder: (context, error, stackTrace) => Image.network(
        url,
        width: 220,
        fit: BoxFit.cover,
        errorBuilder: (context, error, stackTrace) => placeholder,
      ),
      loadingBuilder: (context, child, progress) =>
          progress == null ? child : placeholder,
    );
  }
}
