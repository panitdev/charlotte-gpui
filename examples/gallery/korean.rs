use charlotte_gpui::LabelKey;
use gpui::SharedString;

pub fn translate(key: LabelKey) -> Option<SharedString> {
    Some(match key {
        LabelKey::Menu => "메뉴".into(),
        LabelKey::Select => "선택".into(),
        LabelKey::Close => "닫기".into(),
        LabelKey::Cancel => "취소".into(),
        LabelKey::SortedAscending => "오름차순 정렬".into(),
        LabelKey::SortedDescending => "내림차순 정렬".into(),
        LabelKey::Unsorted => "정렬 안 됨".into(),
        LabelKey::Loading => "불러오는 중".into(),
        LabelKey::EmptyTable => "표시할 항목이 없습니다".into(),
        #[cfg(feature = "labs")]
        LabelKey::Back => "뒤로".into(),
        #[cfg(feature = "labs")]
        LabelKey::ExpandSidebar => "사이드바 펼치기".into(),
        #[cfg(feature = "labs")]
        LabelKey::CollapseSidebar => "사이드바 접기".into(),
        #[cfg(feature = "labs")]
        LabelKey::Collapse => "접기".into(),
        #[cfg(feature = "labs")]
        LabelKey::Pending => "대기 중".into(),
        #[cfg(feature = "labs")]
        LabelKey::Running => "실행 중".into(),
        #[cfg(feature = "labs")]
        LabelKey::Success => "성공".into(),
        #[cfg(feature = "labs")]
        LabelKey::Error => "오류".into(),
        #[cfg(feature = "labs")]
        LabelKey::Thinking => "생각 중".into(),
        #[cfg(feature = "labs")]
        LabelKey::Responding => "응답 중".into(),
        #[cfg(feature = "labs")]
        LabelKey::Stop => "중지".into(),
        #[cfg(feature = "labs")]
        LabelKey::Send => "보내기".into(),
        #[cfg(feature = "labs")]
        LabelKey::Message => "에이전트에게 메시지 보내기".into(),
        #[cfg(feature = "labs")]
        LabelKey::JumpToLatest => "최신 메시지로 이동".into(),
        #[cfg(feature = "labs")]
        LabelKey::NewReplies(count) => format!("새 답변 {count}개").into(),
        _ => return None,
    })
}
