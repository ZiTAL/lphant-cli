using System;
using System.Collections;

namespace eLePhant.eDonkey;

internal class CedonkeyComments : ArrayList
{
	public CElement Element;

	public CedonkeyComments(CElement in_Element)
	{
		Element = in_Element;
	}

	public void NewComment(string userName, byte rating, string strComment)
	{
		if (!m_Contains(userName, rating, strComment))
		{
			CedonkeyComment cedonkeyComment = new CedonkeyComment();
			cedonkeyComment.userName = userName;
			cedonkeyComment.rating = rating;
			cedonkeyComment.strComment = strComment;
			Add(cedonkeyComment);
		}
	}

	public void RefreshList()
	{
		int i = 0;
		Clear();
		if (Element.SourcesList == null)
		{
			return;
		}
		for (; i < Element.SourcesList.Count(); i++)
		{
			CClient cClient = (CClient)Element.SourcesList.Item(i);
			if (cClient.Comment != null || cClient.Rating != 0)
			{
				NewComment(cClient.UserName, cClient.Rating, cClient.Comment);
			}
		}
	}

	private bool m_Contains(string userName, byte rating, string strComment)
	{
		IEnumerator enumerator = GetEnumerator();
		try
		{
			while (enumerator.MoveNext())
			{
				CedonkeyComment cedonkeyComment = (CedonkeyComment)enumerator.Current;
				if (cedonkeyComment.userName == userName && cedonkeyComment.rating == rating && cedonkeyComment.strComment == strComment)
				{
					return true;
				}
			}
		}
		finally
		{
			IDisposable disposable = enumerator as IDisposable;
			if (disposable != null)
			{
				disposable.Dispose();
			}
		}
		return false;
	}
}
