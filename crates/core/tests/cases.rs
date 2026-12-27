//! Hazır vakaların geçerliliği ve kendi kendine puanlama.

use coach_core::cases::{built_in, self_graded, validate};
use coach_core::content::Bank;
use coach_core::error::Error;
use coach_core::model::{Case, Lang};

fn first() -> Case {
    built_in(Lang::Tr).unwrap().remove(0)
}

#[test]
fn built_in_cases_are_valid_and_match_in_both_languages() {
    let (tr, en) = (built_in(Lang::Tr).unwrap(), built_in(Lang::En).unwrap());
    assert!(tr.len() >= 4);
    let shape = |cases: &[Case]| -> Vec<(String, usize, Vec<Option<String>>)> {
        cases
            .iter()
            .map(|case| {
                let topics = case.rubric.iter().map(|criterion| criterion.topic.clone()).collect();
                (case.id.clone(), case.constraints.len(), topics)
            })
            .collect()
    };
    assert_eq!(shape(&tr), shape(&en));

    let bank = Bank::embedded(Lang::Tr).unwrap();
    for case in tr.iter().chain(&en) {
        assert!(case.author.is_none(), "{}", case.id);
        for topic in case.rubric.iter().filter_map(|criterion| criterion.topic.as_ref()) {
            assert!(bank.has_topic(topic), "{}: {topic}", case.id);
        }
    }
}

#[test]
fn incomplete_cases_are_rejected() {
    // Her satır geçerli bir vakanın tek bir yerini bozar.
    let breaks: [fn(&mut Case); 7] = [
        |case| case.id = " ".into(),
        |case| case.situation.clear(),
        |case| case.strong_answer.clear(),
        |case| case.constraints.truncate(2),
        |case| case.rubric.truncate(3),
        |case| case.rubric[0].expect.clear(),
        |case| case.rubric[1].name = case.rubric[0].name.clone(),
    ];
    for (index, spoil) in breaks.iter().enumerate() {
        let mut case = first();
        spoil(&mut case);
        assert!(matches!(validate(&case), Err(Error::InvalidContent { .. })), "{index}");
    }
}

#[test]
fn own_points_become_marks_in_rubric_order() {
    let case = first();
    let result = self_graded(&case, Some(7), &[4, 0, 3, 2, 1], 99).unwrap();
    assert_eq!(result.marks.iter().map(|mark| mark.points).collect::<Vec<_>>(), [4, 0, 3, 2, 1]);
    assert!(result.marks.iter().zip(&case.rubric).all(|(m, c)| m.name == c.name && m.topic == c.topic));
    assert_eq!((result.case, result.job, result.at, result.graded_by), (case.id, Some(7), 99, None));
}

#[test]
fn wrong_number_of_points_or_out_of_range_is_an_error() {
    let case = first();
    for points in [&[4, 4, 4, 4][..], &[4; 6], &[], &[0, 1, 2, 3, 5]] {
        assert!(matches!(self_graded(&case, None, points, 1), Err(Error::InvalidContent { .. })));
    }
}
