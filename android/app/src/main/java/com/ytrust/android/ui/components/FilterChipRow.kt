package com.ytrust.android.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ytrust.android.ui.theme.YtTheme

data class SimpleChip(
    val label: String,
    val selected: Boolean,
)

@Composable
fun YouTubeFilterChipRow(
    chips: List<SimpleChip>,
    onChipClick: (Int) -> Unit,
    modifier: Modifier = Modifier,
    leadingContent: (@Composable () -> Unit)? = null,
) {
    val colors = YtTheme.colors
    LazyRow(
        modifier = modifier
            .fillMaxWidth()
            .background(colors.background)
            .padding(vertical = 8.dp),
        contentPadding = PaddingValues(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leadingContent != null) {
            item(key = "leading") {
                leadingContent()
            }
        }
        itemsIndexed(chips, key = { idx, chip -> "${idx}_${chip.label}" }) { index, chip ->
            val bg = if (chip.selected) colors.chipSelectedBg else colors.chipUnselectedBg
            val fg = if (chip.selected) colors.chipSelectedText else colors.chipUnselectedText
            Box(
                modifier = Modifier
                    .height(32.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(bg)
                    .clickable { onChipClick(index) }
                    .padding(horizontal = 12.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = chip.label,
                    color = fg,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                )
            }
        }
    }
}
