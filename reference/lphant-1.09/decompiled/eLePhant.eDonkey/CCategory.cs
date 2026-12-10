namespace eLePhant.eDonkey;

public class CCategory
{
	private string m_Name;

	private uint m_Color;

	private uint m_ID;

	private string m_AutoString;

	private string m_Folder;

	public string Name
	{
		get
		{
			return m_Name;
		}
		set
		{
			m_Name = value;
		}
	}

	public string AutoString
	{
		get
		{
			return m_AutoString;
		}
		set
		{
			m_AutoString = value;
		}
	}

	public uint Color
	{
		get
		{
			return m_Color;
		}
		set
		{
			m_Color = value;
		}
	}

	public uint ID
	{
		get
		{
			return m_ID;
		}
		set
		{
			m_ID = value;
		}
	}

	public string Folder
	{
		get
		{
			return m_Folder;
		}
		set
		{
			m_Folder = value;
		}
	}
}
